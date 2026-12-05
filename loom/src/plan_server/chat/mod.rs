//! Chat wiring of the planning server: installs the bridge, dispatches browser chat commands and publishes chat frames.

mod access;
pub(super) mod background;
mod dispatch;
mod draft_cmd;
mod draft_continue;
mod drafts;
mod fetch_cmd;
pub mod guidance;
mod kickoff;
mod kickoff_cmd;
pub mod lease;
mod lines;
mod message;
pub mod pins;
mod publish;
mod release;
mod returned;
pub(crate) mod scope;
mod team;
mod write_grant;

#[cfg(test)]
mod draft_seed_contract_tests;
#[cfg(test)]
mod kickoff_fix_contracts;
#[cfg(test)]
mod returned_contract_tests;
#[cfg(test)]
mod start_contract_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_dispatch;
#[cfg(test)]
mod tests_drafts;
#[cfg(test)]
mod tests_returned;

pub(crate) use access::{session_access, SessionAccess};
pub use dispatch::dispatch;
pub(crate) use dispatch::refuse;
pub use drafts::routes;
pub(in crate::plan_server) use drafts::starter_of;
pub(crate) use write_grant::refresh as refresh_write_grant;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::Duration;

use self::guidance::GuidanceProvider;
use self::lease::AuthoringLeases;
use self::lines::{describe, ended_line, started_line};
use self::pins::TextPins;
use super::authoring::{AuthoringEvent, FreeReason};
use super::context::PlanContext;
use super::ids::{BrowserId, PublicId};
use super::lifecycle;
use super::services::Slot;
use super::shutdown::ShutdownHook;
use super::wire::{chat::ChatFrame, message::PlanMessage, team::DraftTeamView};
use crate::plan_session::bridge::host::SessionHost;
use crate::plan_session::bridge::{
    input_unsaved, Bridge, BridgeConfig, BridgeEvent, EndCause, EndMode, TurnPins,
};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::{ChatDelta, SessionView};
use crate::plan_session::scope::KickoffSize;
use crate::plan_session::tmux_host::TmuxHost;
use crate::planning::runtime::RuntimePaths;

/// The draft's kickoff size and its confirmed document path, if any.
pub(crate) fn draft_target(
    ctx: &PlanContext,
    session: &str,
) -> Result<(KickoffSize, Option<String>), String> {
    draft_cmd::known_draft(ctx, ctx.services().chat_state(), session)
        .map(|draft| (draft.size, draft.target))
}

/// What the chat wiring remembers between commands and events.
#[derive(Default)]
pub(super) struct ChatState {
    pub(in crate::plan_server) text_pins: Slot<TextPins>,
    pub(in crate::plan_server) guidance: Slot<dyn GuidanceProvider>,
    /// The browser that started each authoring chat, by session id (px-state-R02).
    starters: Mutex<HashMap<String, PublicId>>,
    session_access: Mutex<HashMap<String, SessionAccess>>,
    published_chat: Mutex<Option<String>>,
    /// The last browser seen holding authoring: the hub addresses the holder by browser.
    holder: Mutex<Option<BrowserId>>,
    /// Held by a start from its take of authoring to its give-back, so another start's take,
    /// reserve and listing check cannot fall in between (`release::give_back`).
    starting: Mutex<()>,
    kickoff: Mutex<kickoff::KickoffTracker>,
    /// The size of each session's kickoff scope, `None` for a session with another scope.
    kickoff_scopes: Mutex<HashMap<String, Option<KickoffSize>>>,
    team: Mutex<Option<DraftTeamView>>,
    /// Held across every read-modify-write of a draft file (`drafts`).
    drafts: Mutex<()>,
    /// Input a restart returned, and the browser it waits for (`returned`).
    returned: Mutex<returned::Returned>,
    /// Held across each computation and write of a hosted write grant (`write_grant`).
    write_grants: Mutex<()>,
}

impl ChatState {
    /// Never taken by the guidance or a bridge listener, which run inside a start.
    fn starting(&self) -> MutexGuard<'_, ()> {
        lock(&self.starting)
    }

    /// What a bridge listener takes instead: `None` while a start holds it.
    fn try_starting(&self) -> Option<MutexGuard<'_, ()>> {
        match self.starting.try_lock() {
            Ok(guard) => Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    fn started(&self, id: String, by: PublicId) {
        lock(&self.starters).insert(id, by);
    }

    fn take_starter(&self, id: &str) -> Option<PublicId> {
        lock(&self.starters).remove(id)
    }

    fn remember_holder(&self, browser: &BrowserId) {
        *lock(&self.holder) = Some(browser.clone());
    }

    /// The remembered browser while it still holds authoring.
    fn holder(&self, ctx: &PlanContext) -> Option<BrowserId> {
        let remembered = lock(&self.holder).clone();
        remembered.filter(|browser| ctx.authoring().is_holder(browser))
    }
}

/// Build the bridge over tmux and wire it to the hub, authoring and shutdown.
pub fn install(ctx: &Arc<PlanContext>) {
    install_with(
        ctx,
        Arc::new(TmuxHost {
            sandbox: crate::planning::sandbox_switch::load(ctx.root()),
        }),
        super::guidance::provider(ctx),
        |_config| {
            #[cfg(not(test))]
            {
                _config.claude_bin = crate::claude::find_claude_path().unwrap_or_default();
            }
        },
    );
}

/// [`install`] over `host`, with `config_overrides` applied to the bridge's configuration.
pub(crate) fn install_with(
    ctx: &Arc<PlanContext>,
    host: Arc<dyn SessionHost>,
    guidance: Arc<dyn GuidanceProvider>,
    config_overrides: impl FnOnce(&mut BridgeConfig),
) -> bool {
    let state = Arc::clone(ctx.services().chat_state());
    let leases = Arc::clone(ctx.services().leases());
    state.guidance.set(guidance);
    let mut config = bridge_config(ctx, &state);
    config_overrides(&mut config);
    let runtime = config.runtime.clone();
    let bridge = Bridge::new(config, host, turn_pins(ctx));
    if !ctx.services().set_bridge(Arc::clone(&bridge)) {
        return false;
    }
    *lock(&state.returned) = returned::load(ctx);
    drafts::sweep(ctx);
    publish::subscribe(ctx, &bridge, &state);
    returned::follow_holder(ctx);
    open_snapshots(ctx, &bridge, &state);
    follow_authoring(ctx, &bridge);
    follow_sessions(ctx, &bridge, state, leases, runtime);
    background::install(ctx, &bridge);
    super::commands::install(ctx, &bridge);
    let (drain, abort) = (Arc::clone(&bridge), Arc::clone(&bridge));
    ctx.shutdown().register(ShutdownHook {
        name: "chat sessions",
        drain: Box::new(move || drain.drain()),
        abort: Box::new(move || abort.abort()),
    });
    let stop = Arc::new(AtomicBool::new(false));
    let driver = bridge.run(Arc::clone(&stop));
    ctx.own_worker("chat driver", driver, Some(Arc::clone(&stop)));
    ctx.services().set_driver_stop(stop);
    spawn_recovery(ctx, &bridge);
    true
}

fn bridge_config(ctx: &PlanContext, state: &Arc<ChatState>) -> BridgeConfig {
    let loom_bin = std::env::current_exe().and_then(|exe| exe.canonicalize());
    let loom_bin = loom_bin.unwrap_or_else(|error| {
        tracing::warn!("chat sessions cannot run their hooks: no loom binary path: {error}");
        PathBuf::new()
    });
    let state = Arc::clone(state);
    BridgeConfig {
        project_root: ctx.root().to_path_buf(),
        runtime: ctx.runtime().clone(),
        loom_bin,
        claude_bin: PathBuf::new(),
        // Unset or empty: the bridge refuses every start with "HOME is not set".
        home: std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default(),
        closing_message: Arc::new(move || {
            state
                .guidance
                .get()
                .map(|provider| provider.closing_message())
                .unwrap_or_default()
        }),
        delivery_timeout: Duration::from_secs(10),
        final_write_bound: Duration::from_secs(600),
        permission_deny_after: Duration::from_secs(3590),
        identity_interval: Duration::from_secs(2),
        tick: Duration::from_millis(200),
        fetch_policy: super::web_fetch::policy(ctx),
    }
}

/// Turn diffs need plan 3's text store; without it turns carry no changed files.
fn turn_pins(ctx: &Arc<PlanContext>) -> Option<Arc<dyn TurnPins>> {
    let store = ctx.services().text_store()?;
    let pins = &ctx.services().chat_state().text_pins;
    Some(pins.get_or_init(|| Arc::new(TextPins::new(store, Arc::downgrade(ctx)))))
}

/// The bridge leaves the holder out of the view; it comes from authoring and presence.
fn with_holder(ctx: &PlanContext, mut session: SessionView) -> SessionView {
    let holder = ctx.authoring().view(ctx.presence()).holder;
    session.holder = holder.as_ref().map(|holder| holder.name.clone());
    session.away_until = holder.and_then(|holder| holder.frees_at);
    session
}

/// A new tab sees queued texts in hosted mode or when its browser holds authoring.
fn open_snapshots(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, state: &Arc<ChatState>) {
    let (weak, bridge, state) = (Arc::downgrade(ctx), Arc::clone(bridge), Arc::clone(state));
    ctx.hub().on_open(Box::new(move |conn| {
        let Some(ctx) = weak.upgrade() else {
            return Vec::new();
        };
        let holder = ctx.acts_as_holder(&conn.browser);
        if holder && !ctx.is_hosted() {
            state.remember_holder(&conn.browser);
        }
        let mut snapshot = bridge.chat_snapshot(holder);
        snapshot.session = snapshot.session.map(|view| with_holder(&ctx, view));
        let mut messages = vec![PlanMessage::Chat(Box::new(ChatFrame::Snapshot(snapshot)))];
        messages.extend(team::snapshots(&state));
        messages.push(drafts::snapshot(&ctx, &state));
        messages.extend(returned::on_open(&ctx, &state, &conn.browser));
        messages
    }));
}

fn follow_authoring(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) {
    let (weak, bridge) = (Arc::downgrade(ctx), Arc::clone(bridge));
    ctx.authoring().subscribe(Box::new(move |event| {
        let Some(ctx) = weak.upgrade() else {
            return;
        };
        if matches!(
            event,
            AuthoringEvent::Freed {
                reason: FreeReason::GraceExpired
            }
        ) {
            end_abandoned_chat(&bridge);
        }
        // The session view names the holder: every tab hears when that changes.
        if let Some(session) = bridge.chat_snapshot(false).session {
            let session = with_holder(&ctx, session);
            let delta = ChatDelta::Session { session };
            ctx.hub().broadcast(&publish::delta_message(delta));
        }
    }));
}

/// Grace expiry ends an authoring chat with a final write; a pressure run is plan 11's to end.
fn end_abandoned_chat(bridge: &Bridge) {
    let Some(id) = bridge.chat_session_id() else {
        return;
    };
    let mut sessions = bridge.sessions().into_iter();
    if !sessions.any(|(listed, kind, _)| listed == id && kind == SessionKind::Authoring) {
        return;
    }
    if let Err(error) = bridge.end(&id, EndMode::FinalWrite, EndCause::GraceExpired) {
        tracing::debug!(session = %id, %error, "grace expiry did not end the chat");
    }
}

fn follow_sessions(
    ctx: &Arc<PlanContext>,
    bridge: &Arc<Bridge>,
    state: Arc<ChatState>,
    leases: Arc<AuthoringLeases>,
    runtime: RuntimePaths,
) {
    // Weak: the bridge owns this listener.
    let (weak, events) = (Arc::downgrade(ctx), Arc::downgrade(bridge));
    bridge.subscribe(Box::new(move |event| {
        let (Some(ctx), Some(bridge)) = (weak.upgrade(), events.upgrade()) else {
            // Shutdown dropped the context: nothing here can save the returned input, and
            // recovery would otherwise remove the session's own copy.
            if matches!(event, BridgeEvent::InputReturned { .. }) {
                input_unsaved();
            }
            return;
        };
        match event {
            BridgeEvent::Started { id, kind } => {
                let (name, socket) = describe(&bridge, &runtime, id, kind);
                lifecycle::line(&started_line(kind, &name, &socket));
            }
            BridgeEvent::Team { id, teammates } => {
                team::publish_draft_team(&ctx, &state, id, teammates);
            }
            BridgeEvent::Ended {
                id,
                kind,
                outcome,
                cause,
            } => {
                clear_session(&ctx, &state, id, *cause);
                let (name, socket) = describe(&bridge, &runtime, id, kind);
                lifecycle::line(&ended_line(id, kind, &name, &socket, outcome));
                let starter = state.take_starter(id);
                // Only the starter's hold ends with its chat, and never under a lease (px-state-R02).
                if let Some(starter) = starter.filter(|_| *kind == SessionKind::Authoring) {
                    release::release_ended(&ctx, &state, &bridge, &leases, starter);
                }
            }
            BridgeEvent::InputReturned { texts, .. } => {
                returned::on_returned(&ctx, &state, texts.clone());
            }
            _ => {}
        }
    }));
}

fn clear_session(ctx: &PlanContext, state: &ChatState, id: &str, cause: Option<EndCause>) {
    if let Some(pins) = state.text_pins.get() {
        pins.forget_session(id);
    }
    state.chat_ended(id);
    team::clear(state, id);
    draft_cmd::ended(ctx, state, id, cause);
}

/// Recovery runs before the first chat can start (the bridge refuses starts until it ends).
fn spawn_recovery(ctx: &PlanContext, bridge: &Arc<Bridge>) {
    let bridge = Arc::clone(bridge);
    let spawned = thread::Builder::new()
        .name("loom-plan-recover".into())
        .spawn(move || {
            for (id, socket, why) in bridge.recover().left_alone {
                let (id, socket) = (lifecycle::safe(&id), lifecycle::safe(&socket));
                let why = lifecycle::safe(&why);
                lifecycle::line(&format!("left alone: session {id}, socket {socket}: {why}"));
            }
        });
    match spawned {
        Ok(worker) => ctx.own_worker("chat recovery", worker, None),
        Err(error) => {
            tracing::warn!("chats stay unavailable: session recovery could not start: {error}")
        }
    }
}

/// Every mutation is a single insert, remove or store (`starting` guards no data), so a
/// poisoned lock is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
