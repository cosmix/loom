//! Follow passage rows on a single hosted worker. LiveDocs delivers batches in path sequence.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Weak};
use std::time::{Duration, Instant};

use super::anchor::Placement;
use crate::plan_server::background::STOP_POLL;
use crate::plan_server::context::PlanContext;
use crate::plan_server::live::text::{
    diff::Hunk,
    position::{map_range_hunks, MappedRange},
};
use crate::plan_server::live::{
    docs::{EditBatch, LiveEvent},
    Live,
};
use crate::plan_server::wire::paths::to_repo_rel;
use anyhow::{Context, Result};

#[path = "records/follower.rs"]
mod store;
mod worker;

pub struct AnchorRow {
    pub anchor: String,
    pub thread: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Default)]
pub struct FollowState {
    /// Last batch sequence and resulting document length.
    paths: HashMap<PathBuf, (u64, usize)>,
}

pub enum FollowOutcome {
    Moved(Vec<(String, Placement)>),
    Remap,
}

pub fn apply_batch(
    state: &mut FollowState,
    anchors: &[AnchorRow],
    batch: &EditBatch,
) -> FollowOutcome {
    let last = state.paths.get(&batch.path).copied();
    let expected = last.map_or((Some(1), batch.before_len), |(seq, len)| {
        (seq.checked_add(1), len)
    });
    if expected != (Some(batch.seq), batch.before_len)
        || anchors
            .iter()
            .any(|a| a.end > batch.before_len || a.start > a.end)
    {
        return FollowOutcome::Remap;
    }
    state
        .paths
        .insert(batch.path.clone(), (batch.seq, batch.after_len));
    let hunks: Vec<_> = batch
        .hunks
        .iter()
        .map(|h| Hunk {
            old: h.old.clone(),
            new: h.new.clone(),
        })
        .collect();
    FollowOutcome::Moved(
        anchors
            .iter()
            .map(|a| {
                let placement = match map_range_hunks(&hunks, a.start..a.end) {
                    MappedRange::Moved(r) | MappedRange::Kept(r) if !r.is_empty() => {
                        Placement::Anchored {
                            start: r.start,
                            end: r.end,
                        }
                    }
                    _ => Placement::PassageRemoved,
                };
                (a.anchor.clone(), placement)
            })
            .collect(),
    )
}

const NAME: &str = "loom-plan-comments";
const TICK: Duration = Duration::from_secs(1);

pub(super) fn start(ctx: &Arc<PlanContext>) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let weak = Arc::downgrade(ctx);
    let started = chrono::Utc::now().to_rfc3339();
    match std::thread::Builder::new()
        .name(NAME.into())
        .spawn(move || run(weak, flag, started))
    {
        Ok(handle) => ctx.own_worker(NAME, handle, Some(stop)),
        Err(error) => tracing::warn!(%error, "could not start comments worker"),
    }
}

enum Work {
    Batch(EditBatch),
    Before(PathBuf, Arc<str>),
    Merge(PathBuf, Arc<str>),
    Write(PathBuf, Arc<str>),
    Removed(PathBuf),
    Moved(PathBuf, PathBuf),
}

fn subscribe(live: &Live, tx: mpsc::Sender<Work>) -> u64 {
    let edits = tx.clone();
    let id = live.docs.subscribe_edits(Box::new(move |b| {
        let _ = edits.send(Work::Batch(b.clone()));
    }));
    live.events.subscribe(Box::new(move |event| {
        let work = match event {
            LiveEvent::BeforeMerge { path, text, .. } => Work::Before(path.clone(), text.clone()),
            LiveEvent::Merged { path, text, .. } => Work::Merge(path.clone(), text.clone()),
            LiveEvent::Written { path, text, .. } => Work::Write(path.clone(), text.clone()),
            LiveEvent::Removed { path, .. } => Work::Removed(path.clone()),
            LiveEvent::Moved { from, to } => Work::Moved(from.clone(), to.clone()),
            _ => return,
        };
        let _ = tx.send(work);
    }));
    id
}

fn run(weak: Weak<PlanContext>, stop: Arc<AtomicBool>, started: String) {
    let live = loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let Some(ctx) = weak.upgrade() else { return };
        // Live is published before its version store. A batch handled before resume would
        // apply offsets of the anchor version's text to a document that changed while the
        // server was down, and resume would then skip that path.
        if let Some(live) = ctx.services().live().filter(|l| l.versions.get().is_some()) {
            break live;
        }
        drop(ctx);
        std::thread::sleep(STOP_POLL);
    };
    let (tx, rx) = mpsc::channel();
    let id = subscribe(&live, tx);
    let mut follower = worker::Worker::default();
    let mut interrupted = None;
    if let Some(ctx) = weak.upgrade() {
        recover(&ctx, &live, &started, &mut interrupted);
        follower.pin_writes(&ctx, &live);
    }
    let mut tick = Instant::now() + TICK;
    while !stop.load(Ordering::Acquire) {
        let work = rx.recv_timeout(
            tick.saturating_duration_since(Instant::now())
                .min(STOP_POLL),
        );
        let Some(ctx) = weak.upgrade() else { break };
        match work {
            Ok(work) => {
                if follower.handle(&ctx, &live, work).is_err() {
                    tracing::warn!("could not follow comment anchors");
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if Instant::now() >= tick {
            recover(&ctx, &live, &started, &mut interrupted);
            follower.pin_writes(&ctx, &live);
            tick = Instant::now() + TICK;
        }
    }
    live.docs.unsubscribe(id);
}

fn recover(ctx: &PlanContext, live: &Live, started: &str, pending: &mut Option<Vec<String>>) {
    if live.versions.get().is_none() {
        return;
    }
    if pending.is_none() {
        match super::suggest::interrupted(ctx, started) {
            Ok(ids) => *pending = Some(ids),
            Err(_) => {
                tracing::warn!("could not read interrupted suggestion claims");
                return;
            }
        }
    }
    if let Some(ids) = pending {
        ids.retain(|id| {
            let retry = super::suggest::settle(ctx, live, id).is_err();
            if retry {
                tracing::warn!("could not settle interrupted suggestion");
            }
            retry
        });
    }
}

fn repo(ctx: &PlanContext, path: &Path) -> Result<String> {
    Ok(to_repo_rel(
        path.to_str().context("non-UTF-8 live document path")?,
        &ctx.docs_root()?,
    ))
}

#[cfg(test)]
mod tests;
