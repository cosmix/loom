//! Wires the queue into one server: the ledger reads it works from, the session ends it
//! follows, the plans that finish and the server's stop. No sort result outlives the server
//! that started its sort: they are removed at install and at the stop.
//!
//! The queue holds its lock while it starts, stops and finishes a session, and the bridge may
//! call a listener on that same thread. The listener therefore only passes the end on to a
//! worker thread, which tells the queue.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use super::spawner::{remove_results, RealSortSpawner};
use super::{inputs, request_sort, SortQueue, SortSetting, SortSpawner, Trigger};
use crate::plan_server::context::PlanContext;
use crate::plan_server::lifecycle::{line, safe};
use crate::plan_server::shutdown::ShutdownHook;
use crate::plan_session::bridge::{BridgeEvent, EndOutcome};
use crate::plan_session::kind::{SessionKind, SORT_RESULTS_DIR};
use crate::planning::findings::reason;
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
    let results = ctx.runtime().dir.join(SORT_RESULTS_DIR);
    remove_results(&results);
    follow_sessions(ctx, &queue);
    watch_done_plans(ctx);
    ctx.shutdown().register(ShutdownHook {
        name: "findings sort",
        drain: Box::new(move || {
            queue.shutdown();
            remove_results(&results);
        }),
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

/// What the worker hears from the bridge: a sort session that launched, and every end.
pub(super) enum Heard {
    Started(String),
    Ended(String, SessionKind, EndOutcome),
}

/// The sort sessions that launched, so a failure reads as a failed start or a failed run.
#[derive(Default)]
pub(super) struct Follow {
    launched: HashSet<String>,
}

impl Follow {
    pub(super) fn heard(&mut self, queue: &SortQueue, heard: Heard) {
        match heard {
            Heard::Started(id) => {
                self.launched.insert(id);
            }
            Heard::Ended(id, kind, outcome) => {
                let launched = self.launched.remove(&id);
                let home = dirs::home_dir();
                let failure = failure_detail(launched, &outcome, home.as_deref());
                session_ended(queue, &id, &kind, failure.as_deref());
            }
        }
    }
}

/// The page's text for a session that ended `outcome`: `None` unless it failed. The bridge's
/// message is cut to one bounded line, with the server's home written `~`.
pub(super) fn failure_detail(
    launched: bool,
    outcome: &EndOutcome,
    home: Option<&Path>,
) -> Option<String> {
    let EndOutcome::Failed(why) = outcome else {
        return None;
    };
    let lead = if launched {
        "the session failed"
    } else {
        "the session could not start"
    };
    let home = home.and_then(Path::to_str).filter(|home| home.len() > 1);
    let why = home.map_or_else(
        || why.clone(),
        |home| why.replace(&format!("{home}/"), "~/"),
    );
    Some(match reason(&why) {
        Some(why) => format!("{lead}: {why}"),
        None => lead.to_owned(),
    })
}

/// Pass every ended bridge session to the queue, and run its clock.
fn follow_sessions(ctx: &Arc<PlanContext>, queue: &Arc<SortQueue>) {
    let (send, heard) = mpsc::channel();
    if let Some(bridge) = ctx.services().bridge() {
        bridge.subscribe(Box::new(move |event| {
            let heard = match event {
                BridgeEvent::Started { id, kind } if *kind == SessionKind::FindingsSort => {
                    Heard::Started(id.clone())
                }
                BridgeEvent::Ended {
                    id, kind, outcome, ..
                } => Heard::Ended(id.clone(), kind.clone(), outcome.clone()),
                _ => return,
            };
            // The worker is gone only once the server stops.
            let _ = send.send(heard);
        }));
    }
    let (weak_ctx, weak_queue) = (Arc::downgrade(ctx), Arc::downgrade(queue));
    let spawned = thread::Builder::new()
        .name("loom-plan-findings-sort".into())
        .spawn(move || work(&weak_ctx, &weak_queue, &heard));
    match spawned {
        Ok(worker) => ctx.own_worker("findings sort", worker, None),
        Err(error) => line(&format!(
            "findings sort: no worker thread, ends and time limits go unnoticed: {}",
            safe(&error.to_string())
        )),
    }
}

/// Until the server stops or its context is gone.
fn work(ctx: &Weak<PlanContext>, queue: &Weak<SortQueue>, heard: &Receiver<Heard>) {
    let mut next = Instant::now() + TICK;
    let mut follow = Follow::default();
    loop {
        let received = heard.recv_timeout(SLICE);
        let (Some(ctx), Some(queue)) = (ctx.upgrade(), queue.upgrade()) else {
            return;
        };
        if ctx.is_stopping() {
            return;
        }
        match received {
            Ok(heard) => follow.heard(&queue, heard),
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
/// `failure` is the page's text for a session that failed.
pub(super) fn session_ended(
    queue: &SortQueue,
    id: &str,
    kind: &SessionKind,
    failure: Option<&str>,
) {
    if *kind == SessionKind::FindingsSort {
        match failure {
            Some(detail) => queue.session_failed(id, detail),
            None => queue.session_ended(id),
        }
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
