//! Chat wiring of the planning server: installs the bridge, dispatches browser chat commands and publishes chat frames.

mod access;
mod authoring_follow;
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
mod room_install;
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
pub(crate) use release::give_back;
pub(crate) use write_grant::refresh as refresh_write_grant;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use self::config::{bridge_config, turn_pins};
use self::guidance::GuidanceProvider;
use self::pins::TextPins;
use super::context::PlanContext;
use super::services::Slot;
use super::wire::team::DraftTeamView;
use crate::plan_session::bridge::host::SessionHost;
use crate::plan_session::bridge::{input_unsaved, Bridge, BridgeConfig, BridgeEvent, EndCause};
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
    session_access: Mutex<HashMap<String, SessionAccess>>,
    published_chat: Mutex<Option<String>>,
    /// The bridge sessions of rooms this run's recovery made dormant: their input is already
    /// back in the room's queue.
    recovered_rooms: Mutex<HashSet<String>>,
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
    pub(in crate::plan_server) fn starting(&self) -> MutexGuard<'_, ()> {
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
    bridge.enable_rooms(room_install::turn_cap(ctx));
    if !ctx.services().set_bridge(Arc::clone(&bridge)) {
        return false;
    }
    if let Err(error) = room_install::install(ctx, &bridge) {
        tracing::error!(%error, "chat room installation failed");
        return false;
    }
    *lock(&state.returned) = returned::load(ctx);
    drafts::sweep(ctx);
    if let Err(error) = publish::subscribe(ctx, &bridge) {
        tracing::error!(%error, "chat publisher installation failed");
        return false;
    }
    returned::follow_holder(ctx);
    publish::open_snapshots(ctx, &bridge, &state);
    if !ctx.is_hosted() {
        authoring_follow::install(ctx, &bridge);
    }
    follow_sessions(ctx, &bridge, runtime);
    background::install(ctx, &bridge);
    super::commands::install(ctx, &bridge);
    room_install::install_shutdown(ctx, &bridge);
    let stop = Arc::new(AtomicBool::new(false));
    let driver = bridge.run(Arc::clone(&stop));
    ctx.own_worker("chat driver", driver, Some(Arc::clone(&stop)));
    ctx.services().set_driver_stop(stop);
    room_install::spawn_recovery(ctx, &bridge);
    true
}

fn follow_sessions(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, runtime: RuntimePaths) {
    // An end has already removed its session from the bridge.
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
        lines::log_session(&bridge, &runtime, event, &descriptions);
        let state = ctx.services().chat_state();
        match event {
            BridgeEvent::Ended { id, .. } => state.chat_ended(id),
            // Inline: `input_unsaved` answers the thread that runs this listener.
            BridgeEvent::InputReturned { id, texts }
                if !lock(&state.recovered_rooms).contains(id) =>
            {
                returned::input_returned(&ctx, state, texts);
            }
            _ => {}
        }
    }));
}

/// Runs on the chat publisher's thread.
fn session_event(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, event: &BridgeEvent) {
    let state = ctx.services().chat_state();
    match event {
        BridgeEvent::Team { id, teammates } => team::publish_draft_team(ctx, state, id, teammates),
        BridgeEvent::Ended {
            id, kind, cause, ..
        } => {
            clear_session(ctx, state, id, *cause);
            if !ctx.is_hosted() && !kind.is_background() {
                release::release_ended(ctx, state, bridge, ctx.services().leases());
            }
        }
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

/// Every mutation is a single insert, remove or store (`starting` guards no data), so a
/// poisoned lock is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
