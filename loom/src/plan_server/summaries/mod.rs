//! Summary rebuilds: the scheduler, its facade, the real session spawner, claim attribution and routes.

pub mod attribution;
mod backend;
pub mod codex_spawner;
pub mod rebuilds;
pub mod routes;
pub mod scheduler;
pub mod spawner;
#[cfg(test)]
mod tests_shutdown;

pub use routes::routes;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use self::backend::BackendSpawner;
use self::codex_spawner::FORCE_AFTER;
use self::rebuilds::Rebuilds;
use super::concept::ConceptState;
use super::context::PlanContext;
use super::lifecycle::{line, safe};
use super::shutdown::ShutdownHook;
use crate::plan_session::bridge::Bridge;
use crate::plan_session::model::SessionState;
use crate::quota::poller::spawn_quota_poller;
use crate::user_config::{self, ConfigValue};

const AUTO_KEY: &str = "plan.summaries_auto";

/// How often the running session's claims and its stall are checked.
const TICK: Duration = Duration::from_secs(5);
/// How often the tick thread looks for the server stopping.
const TICK_SLICE: Duration = Duration::from_millis(250);

/// Install [`Rebuilds`] and feed it: the start-up sweep after the bridge's
/// recovery, every summary engine update, the bridge's events, a 5 s tick, the quota poller
/// and the server's stop. Needs concept mode's `ConceptState` and the chat's `Bridge`, so it
/// is installed after both.
///
/// The facade starts sessions through a `BackendSpawner`, which picks the Claude bridge spawner
/// or `CodexSummarySpawner` (a Codex job outside the bridge) on each start, by
/// `plan.summary_backend`.
pub fn install(ctx: &Arc<PlanContext>) {
    let rebuilds = Rebuilds::with_spawner(ctx, Arc::new(BackendSpawner::new(ctx)));
    if !ctx.services().set_rebuilds(Arc::clone(&rebuilds)) {
        return;
    }
    let auto_enabled = ctx.hosted().map_or_else(
        || solo_auto_enabled(ctx.root()),
        |hosted| hosted.config.summaries_auto,
    );
    rebuilds.set_auto(auto_enabled);
    let concept = ctx.services().concept();
    let bridge = ctx.services().bridge();
    match (&concept, &bridge) {
        (Some(concept), Some(bridge)) => {
            // Subscribed first: the recovery callback below runs at once when recovery is
            // already done, and a session it starts must have its events seen.
            follow_bridge(bridge, &rebuilds);
            after_recovery(bridge, concept, &rebuilds);
        }
        _ => line("summaries: no rebuilds: concept mode or the session bridge is missing"),
    }
    if let Some(concept) = &concept {
        follow_engine(concept, &rebuilds);
    }
    spawn_tick(ctx, &rebuilds);
    let stop = start_quota_poller(ctx, spawn_quota_poller);
    register_shutdown(ctx, &rebuilds, stop);
}

fn solo_auto_enabled(root: &Path) -> bool {
    let value =
        user_config::keys::spec(AUTO_KEY).and_then(|spec| user_config::load_strict(root, spec));
    let reason = match value {
        Ok(ConfigValue::Bool(enabled)) => return enabled,
        Ok(_) => "expected a boolean".to_owned(),
        Err(error) => safe(&format!("{error:#}")),
    };
    line(&format!(
        "summaries: could not read {AUTO_KEY}: {reason}; keeping it enabled"
    ));
    true
}

/// Start the quota poller detached from the server's stop if its stop flag can be installed.
///
/// Stop holds the listener until owned work has settled, so a stopped server's state is
/// final when its address frees. The poller writes only the quota caches (the project's
/// `quota/` under the runtime dir and the machine-wide `~/.loom/quota`), which the daemon's
/// own poller writes concurrently and every reader takes as a timestamped snapshot. A poll
/// in flight cannot be interrupted (keychain subprocess, account file lock, HTTPS call up
/// to 10 s), so joining it would make stop report "still stopping". It is told to stop
/// and left to finish its current poll. Revisit if the poller ever writes server state.
fn start_quota_poller(
    ctx: &Arc<PlanContext>,
    spawn: impl FnOnce(PathBuf, Arc<AtomicBool>) -> JoinHandle<()>,
) -> Option<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    if !ctx.services().set_poller_stop(Arc::clone(&stop)) {
        return None;
    }
    drop(spawn(ctx.runtime().dir.clone(), Arc::clone(&stop)));
    Some(stop)
}

/// Plan 7's recovery ends the sessions of the last server before this callback runs (at once
/// when recovery is already done): sweep their claims, then queue what the engine's first
/// evaluation found out of date.
fn after_recovery(bridge: &Arc<Bridge>, concept: &Arc<ConceptState>, rebuilds: &Arc<Rebuilds>) {
    let (events, weak) = (Arc::downgrade(bridge), Arc::downgrade(rebuilds));
    let concept = Arc::clone(concept);
    bridge.on_recovered(Box::new(move |report| {
        let (Some(bridge), Some(rebuilds)) = (events.upgrade(), weak.upgrade()) else {
            return;
        };
        let ended =
            |state: &SessionState| matches!(state, SessionState::Ended | SessionState::Failed);
        let sessions = bridge.sessions().into_iter();
        let live: Vec<String> = sessions
            .filter(|(_, _, state)| !ended(state))
            .map(|(id, ..)| id)
            .collect();
        let left_alone: Vec<String> = report
            .left_alone
            .iter()
            .map(|(id, ..)| id.clone())
            .collect();
        rebuilds.after_recovery(&live, &left_alone, concept.latest());
    }));
}

fn follow_bridge(bridge: &Arc<Bridge>, rebuilds: &Arc<Rebuilds>) {
    // Weak: the bridge owns this listener.
    let (events, weak) = (Arc::downgrade(bridge), Arc::downgrade(rebuilds));
    bridge.subscribe(Box::new(move |event| {
        if let (Some(bridge), Some(rebuilds)) = (events.upgrade(), weak.upgrade()) {
            rebuilds.on_bridge_event(&bridge, event);
        }
    }));
}

/// Plan 5 owns the summary engine and hands every update to its subscribers.
fn follow_engine(concept: &ConceptState, rebuilds: &Arc<Rebuilds>) {
    let weak = Arc::downgrade(rebuilds);
    concept.subscribe(Box::new(move |_, update| {
        if let Some(rebuilds) = weak.upgrade() {
            rebuilds.on_update(update);
        }
    }));
}

fn spawn_tick(ctx: &Arc<PlanContext>, rebuilds: &Arc<Rebuilds>) {
    let (weak, rebuilds) = (Arc::downgrade(ctx), Arc::downgrade(rebuilds));
    let spawned = thread::Builder::new()
        .name("loom-plan-summaries".into())
        .spawn(move || run_ticks(&weak, &rebuilds));
    match spawned {
        Ok(worker) => ctx.own_worker("summary tick", worker, None),
        Err(error) => line(&format!(
            "summaries: no tick thread, stalls go unnoticed: {}",
            safe(&error.to_string())
        )),
    }
}

/// Tick every [`TICK`] until the server stops or its context is gone.
fn run_ticks(ctx: &Weak<PlanContext>, rebuilds: &Weak<Rebuilds>) {
    let mut next = Instant::now() + TICK;
    loop {
        thread::sleep(TICK_SLICE);
        let (Some(ctx), Some(rebuilds)) = (ctx.upgrade(), rebuilds.upgrade()) else {
            return;
        };
        if ctx.is_stopping() {
            return;
        }
        if Instant::now() >= next {
            rebuilds.tick();
            next = Instant::now() + TICK;
        }
    }
}

/// The first Ctrl-C drops the queue and the question and stops the quota poller. The bridge
/// drain ends bridge sessions; this drain also stops the Codex jobs, which the bridge does not
/// know, and stays until they are gone: up to [`FORCE_AFTER`], then they are forced. The abort
/// ends that wait and forces them itself, without blocking, since the process exits right after.
fn register_shutdown(
    ctx: &Arc<PlanContext>,
    rebuilds: &Arc<Rebuilds>,
    stop: Option<Arc<AtomicBool>>,
) {
    let (weak, abort_weak) = (Arc::downgrade(rebuilds), Arc::downgrade(rebuilds));
    let (abort_stop, aborted) = (stop.clone(), Arc::new(AtomicBool::new(false)));
    let wait_aborted = Arc::clone(&aborted);
    ctx.shutdown().register(ShutdownHook {
        name: "summaries",
        drain: Box::new(move || {
            if let Some(stop) = &stop {
                stop.store(true, Ordering::SeqCst);
            }
            if let Some(rebuilds) = weak.upgrade() {
                rebuilds.server_stopping();
                rebuilds.force_stopped_jobs(FORCE_AFTER, &wait_aborted);
            }
        }),
        abort: Box::new(move || {
            if let Some(stop) = &abort_stop {
                stop.store(true, Ordering::SeqCst);
            }
            aborted.store(true, Ordering::SeqCst);
            if let Some(rebuilds) = abort_weak.upgrade() {
                rebuilds.force_stopped_jobs(Duration::ZERO, &aborted);
            }
        }),
    });
}
