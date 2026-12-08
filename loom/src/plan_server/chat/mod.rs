//! Chat wiring of the planning server: installs the bridge, dispatches browser chat commands and publishes chat frames.

mod access;
pub(super) mod background;
mod config;
mod controls;
mod dispatch;
mod draft_cmd;
mod draft_continue;
mod drafts;
mod fetch_cmd;
pub mod guidance;
mod hosted_publish;
mod kickoff;
mod kickoff_cmd;
pub mod lease;
mod lines;
mod message;
pub mod pins;
mod publish;
mod release;
mod returned;
mod room_start;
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
mod scope_contract_tests;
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

pub(super) use access::running_ids;
pub(crate) use access::{retained_room, session_access, SessionAccess};
pub use dispatch::dispatch;
pub(in crate::plan_server) use dispatch::offer_beside_chip;
pub(crate) use dispatch::refuse;
pub use drafts::routes;
pub(in crate::plan_server) use drafts::{held_by_head, starter_of};
pub(crate) use write_grant::refresh as refresh_write_grant;

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;

use self::config::{bridge_config, turn_pins};
use self::guidance::GuidanceProvider;
use self::pins::TextPins;
use super::authoring::{AuthoringEvent, FreeReason};
use super::collab::rooms;
use super::context::PlanContext;
use super::ids::{BrowserId, PublicId};
use super::lifecycle;
use super::services::Slot;
use super::shutdown::ShutdownHook;
use super::wire::team::DraftTeamView;
use crate::plan_session::bridge::host::SessionHost;
use crate::plan_session::bridge::{
    input_unsaved, Bridge, BridgeConfig, BridgeEvent, EndCause, EndMode,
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
    pub(crate) rooms: crate::plan_server::collab::rooms::room::Membership,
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
    /// Generation of the most recent hosted write grant update.
    write_grants: Mutex<u64>,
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
    state.guidance.set(guidance);
    let mut config = bridge_config(ctx, &state);
    config_overrides(&mut config);
    let runtime = config.runtime.clone();
    let bridge = Bridge::new(config, host, turn_pins(ctx));
    if let Some(hosted) = ctx.hosted() {
        bridge.enable_rooms(hosted.config.claude_turns);
    }
    if !ctx.services().set_bridge(Arc::clone(&bridge)) {
        return false;
    }
    if let Err(error) = install_rooms(ctx, &bridge) {
        tracing::error!(%error, "chat room installation failed");
        return false;
    }
    *lock(&state.returned) = returned::load(ctx);
    drafts::sweep(ctx);
    if let Err(error) = publish::subscribe(ctx, &bridge, &state) {
        tracing::error!(%error, "chat publisher installation failed");
        return false;
    }
    returned::follow_holder(ctx);
    publish::open_snapshots(ctx, &bridge, &state);
    if !ctx.is_hosted() {
        follow_authoring(ctx, &bridge);
    }
    follow_sessions(ctx, &bridge, runtime);
    background::install(ctx, &bridge);
    super::commands::install(ctx, &bridge);
    install_shutdown(ctx, &bridge);
    let stop = Arc::new(AtomicBool::new(false));
    let driver = bridge.run(Arc::clone(&stop));
    ctx.own_worker("chat driver", driver, Some(Arc::clone(&stop)));
    ctx.services().set_driver_stop(stop);
    spawn_recovery(ctx, &bridge);
    true
}

fn install_shutdown(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) {
    let (drain, abort) = (Arc::clone(bridge), Arc::clone(bridge));
    let weak = Arc::downgrade(ctx);
    ctx.shutdown().register(ShutdownHook {
        name: "chat sessions",
        drain: Box::new(move || {
            drain.drain();
            if let Some(ctx) = weak.upgrade().filter(|ctx| ctx.is_hosted()) {
                if let Err(error) = rooms::flush(&ctx) {
                    tracing::warn!(%error, "could not finish room updates during shutdown");
                }
            }
        }),
        abort: Box::new(move || abort.abort()),
    });
}

fn install_rooms(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) -> anyhow::Result<()> {
    let Some(hosted) = ctx.hosted() else {
        return Ok(());
    };
    let now = chrono::Utc::now().to_rfc3339();
    hosted
        .records
        .write(|tx| rooms::restart::recover(tx, &now))?;
    let start: rooms::RoomStart = room_start::request;
    rooms::install(ctx, bridge, start)?;
    if let Some(pins) = ctx.services().chat_state().text_pins.get() {
        let weak = Arc::downgrade(ctx);
        pins.set_turn_context(Box::new(move |id| {
            weak.upgrade()
                .and_then(|ctx| rooms::turn_context(&ctx, id))
                .unwrap_or_else(|| (id.to_owned(), None))
        }));
    }
    Ok(())
}

/// The bridge leaves the holder out of the view; it comes from authoring and presence.
fn with_holder(ctx: &PlanContext, mut session: SessionView) -> SessionView {
    let holder = ctx.authoring().view(ctx.presence()).holder;
    session.holder = holder.as_ref().map(|holder| holder.name.clone());
    session.away_until = holder.and_then(|holder| holder.frees_at);
    session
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

fn follow_sessions(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, runtime: RuntimePaths) {
    // A hosted end has already removed its session from the bridge.
    let descriptions = Mutex::new(HashMap::new());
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
        lines::log_session(&bridge, &runtime, event, ctx.is_hosted(), &descriptions);
        if let BridgeEvent::Ended { id, .. } = event {
            ctx.services().chat_state().chat_ended(id);
        }
        if !ctx.is_hosted() {
            session_event(&ctx, &bridge, event);
        }
    }));
}

fn session_event(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, event: &BridgeEvent) {
    let state = ctx.services().chat_state();
    match event {
        BridgeEvent::Team { id, teammates } => team::publish_draft_team(ctx, state, id, teammates),
        BridgeEvent::Ended {
            id, kind, cause, ..
        } => {
            clear_session(ctx, state, id, *cause);
            let starter = state.take_starter(id);
            if let Some(starter) = starter.filter(|_| *kind == SessionKind::Authoring) {
                release::release_ended(ctx, state, bridge, ctx.services().leases(), starter);
            }
        }
        BridgeEvent::InputReturned { texts, .. } => returned::input_returned(ctx, state, texts),
        _ => {}
    }
}

fn clear_session(ctx: &PlanContext, state: &ChatState, id: &str, cause: Option<EndCause>) {
    if let Some(pins) = state.text_pins.get() {
        pins.forget_session(id);
    }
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
