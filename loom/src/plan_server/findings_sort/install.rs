//! Wires the queue into one server: the ledger reads it works from, the session ends it
//! follows, the plans that finish and the server's stop.
//!
//! The queue holds its lock while it starts, stops and finishes a session, and the bridge may
//! call a listener on that same thread. The listener therefore only passes the end on to a
//! worker thread, which tells the queue.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use super::spawner::RealSortSpawner;
use super::{inputs, request_sort, SortQueue, SortSetting, SortSpawner, Trigger};
use crate::plan_server::context::PlanContext;
use crate::plan_server::lifecycle::{line, safe};
use crate::plan_server::shutdown::ShutdownHook;
use crate::plan_session::bridge::BridgeEvent;
use crate::plan_session::kind::SessionKind;
use crate::planning::project::Project;
use crate::planning::slug::PlanState;

/// How often a running sort is checked against its time limit.
const TICK: Duration = Duration::from_secs(30);
/// How often the worker looks for the server stopping.
const SLICE: Duration = Duration::from_millis(250);

/// Each feature's finished plans.
type DonePlans = BTreeMap<String, BTreeSet<String>>;

/// Needs the chat's session bridge, so it is installed after the chat.
pub(in crate::plan_server) fn install(ctx: &Arc<PlanContext>) {
    install_with(ctx, Arc::new(RealSortSpawner::new(ctx)));
}

pub(super) fn install_with(ctx: &Arc<PlanContext>, spawner: Arc<dyn SortSpawner>) {
    let queue = Arc::new(new_queue(ctx, spawner));
    if !ctx.services().set_sort_queue(Arc::clone(&queue)) {
        return;
    }
    follow_sessions(ctx, &queue);
    watch_done_plans(ctx);
    ctx.shutdown().register(ShutdownHook {
        name: "findings sort",
        drain: Box::new(move || queue.shutdown()),
        abort: Box::new(|| {}),
    });
}

fn new_queue(ctx: &Arc<PlanContext>, spawner: Arc<dyn SortSpawner>) -> SortQueue {
    // Weak: the context's services own the queue.
    let root = ctx.root().to_path_buf();
    let (unsorted, recheck) = (Arc::downgrade(ctx), Arc::downgrade(ctx));
    SortQueue::new(
        spawner,
        Box::new(move || -> SortSetting { inputs::setting(&root) }),
        Box::new(move |feature| ids(&unsorted, feature, inputs::unsorted)),
        Box::new(move |feature| ids(&recheck, feature, inputs::recheck)),
        Box::new(Instant::now),
    )
}

fn ids(
    ctx: &Weak<PlanContext>,
    feature: &str,
    read: fn(&PlanContext, &str) -> Vec<String>,
) -> Vec<String> {
    ctx.upgrade()
        .map_or_else(Vec::new, |ctx| read(&ctx, feature))
}

/// Pass every ended bridge session to the queue, and run its clock.
fn follow_sessions(ctx: &Arc<PlanContext>, queue: &Arc<SortQueue>) {
    let (send, ended) = mpsc::channel();
    if let Some(bridge) = ctx.services().bridge() {
        bridge.subscribe(Box::new(move |event| {
            if let BridgeEvent::Ended { id, kind, .. } = event {
                // The worker is gone only once the server stops.
                let _ = send.send((id.clone(), kind.clone()));
            }
        }));
    }
    let (weak_ctx, weak_queue) = (Arc::downgrade(ctx), Arc::downgrade(queue));
    let spawned = thread::Builder::new()
        .name("loom-plan-findings-sort".into())
        .spawn(move || work(&weak_ctx, &weak_queue, &ended));
    match spawned {
        Ok(worker) => ctx.own_worker("findings sort", worker, None),
        Err(error) => line(&format!(
            "findings sort: no worker thread, ends and time limits go unnoticed: {}",
            safe(&error.to_string())
        )),
    }
}

/// Until the server stops or its context is gone.
fn work(ctx: &Weak<PlanContext>, queue: &Weak<SortQueue>, ended: &Receiver<(String, SessionKind)>) {
    let mut next = Instant::now() + TICK;
    loop {
        let received = ended.recv_timeout(SLICE);
        let (Some(ctx), Some(queue)) = (ctx.upgrade(), queue.upgrade()) else {
            return;
        };
        if ctx.is_stopping() {
            return;
        }
        match received {
            Ok((id, kind)) => session_ended(&queue, &id, &kind),
            Err(RecvTimeoutError::Timeout) => {}
            // No bridge, so nothing ends; the clock still runs.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(SLICE),
        }
        if Instant::now() >= next {
            queue.tick();
            next = Instant::now() + TICK;
        }
    }
}

/// A sort's end applies its result; any background end may free the slot a sort waits for.
pub(super) fn session_ended(queue: &SortQueue, id: &str, kind: &SessionKind) {
    if *kind == SessionKind::FindingsSort {
        queue.session_ended(id);
    }
    if kind.is_background() {
        queue.background_slot_freed();
    }
}

/// Ask for a recheck of a feature each time one of its plans finishes.
fn watch_done_plans(ctx: &Arc<PlanContext>) {
    let seen = Mutex::new(done_plans(&ctx.project()));
    ctx.on_batch(Box::new(move |ctx, _batch| {
        let done = done_plans(&ctx.project());
        let gained: Vec<String> = {
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            let gained = done
                .iter()
                .filter(|(feature, plans)| {
                    let known = seen.get(*feature);
                    !known.is_some_and(|known| plans.is_subset(known))
                })
                .map(|(feature, _)| feature.clone())
                .collect();
            *seen = done;
            gained
        };
        for feature in gained {
            request_sort(ctx, &feature, Trigger::PlanDone);
        }
    }));
}

fn done_plans(project: &Project) -> DonePlans {
    let mut done = DonePlans::new();
    let plans = project.tree.plans.values();
    for plan in plans.filter(|plan| plan.state == PlanState::Done) {
        if let Some(feature) = &plan.feature {
            let slugs = done.entry(feature.clone()).or_default();
            slugs.insert(plan.slug.clone());
        }
    }
    done
}
