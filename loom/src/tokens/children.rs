//! Token accounting for native subagents.

use std::collections::{BTreeMap, BTreeSet};
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::Value;

use super::accumulate::{AgentState, NativeUnit};
use super::checkpoint::Checkpoint;
use super::discover::{codex_source, resolve_threads, rollout_files, rollout_thread_id, Source};
use super::model::TokenUsage;
use super::source_read::read_sources;
use super::tail::{next_line, MAX_LINE_BYTES};
use super::tracker::LastLine;
use super::CODEX_PREFIX;
use crate::fs::safe_fs::open_read_no_follow;
use crate::native_worker::index::{self, NativeThread, NativeUsage};
use crate::native_worker::machine::children::child_id;
use crate::native_worker::model::{NativeUnitState, Provider};

/// One child's tokens as loom's readers count them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildTokens {
    pub unit_id: String,
    pub child_id: String,
    /// The provider reported figures of this child.
    pub reported: bool,
    /// Input, cache and output tokens counted for it.
    pub total: u64,
    /// Rows the reader left uncounted because they replay history from
    /// before the child started (a Codex fork).
    pub replayed_rows: usize,
}

/// Whether a row stamped `at` replays history from before `not_before`, the
/// start of the child whose rollout holds it. Compared at full precision: a
/// replayed row and the child's start often share a second.
pub(crate) fn replayed(at: DateTime<Utc>, not_before: Option<DateTime<Utc>>) -> bool {
    not_before.is_some_and(|start| at < start)
}

/// A Codex thread whose rollout counts for a stage.
pub(super) struct StageThread {
    pub(super) stage_id: String,
    pub(super) thread_id: String,
    pub(super) unit: NativeUnit,
    /// See [`Source::not_before`].
    pub(super) not_before: Option<DateTime<Utc>>,
}

impl StageThread {
    /// A worker's own thread: every row counts.
    pub(super) fn worker(stage_id: &str, thread: NativeThread) -> Self {
        Self {
            stage_id: stage_id.to_owned(),
            thread_id: thread.thread_id,
            unit: NativeUnit {
                unit_id: thread.unit_id,
                model: thread.requested_model,
                effort: thread.requested_effort,
            },
            not_before: None,
        }
    }

    /// A worker's child thread: rows count from the child's start on.
    pub(super) fn child(stage_id: &str, thread: NativeThread) -> Self {
        let not_before = Some(thread.started_at);
        Self {
            not_before,
            ..Self::worker(stage_id, thread)
        }
    }
}

/// The readable invocations of `stage_id` under `work_root`, newest first: what
/// [`child_threads_in`] takes.
pub(crate) fn readable_units(work_root: &Path, stage_id: &str) -> Vec<NativeUnitState> {
    index::stage_units(work_root, stage_id)
        .into_iter()
        .filter_map(Result::ok)
        .collect()
}

/// One `NativeThread` per child thread of every Codex invocation of
/// `units`: the child's id, the parent's unit, invocation, model and effort,
/// and `started_at` the child's `first_seen`, before which none of its rows count.
pub fn child_threads_in(units: &[NativeUnitState]) -> Vec<NativeThread> {
    let codex = units
        .iter()
        .filter(|unit| unit.manifest.provider == Provider::Codex);
    codex
        .flat_map(|unit| {
            unit.children.iter().filter_map(|child| {
                Some(NativeThread {
                    thread_id: child_id(&child.id)?,
                    unit_id: unit.manifest.unit_id.clone(),
                    invocation_id: unit.manifest.invocation_id.clone(),
                    requested_model: unit.manifest.model.clone(),
                    requested_effort: unit.manifest.effort.clone(),
                    started_at: child.first_seen,
                })
            })
        })
        .collect()
}

/// The count of native units of the run under `work_dir` (every stage)
/// with at least one child whose `ChildTokens.reported` is false. Stage
/// `admission`'s statistics record reads it at run end (NS7: never a silent zero).
pub fn unreported_units(work_dir: &Path) -> u64 {
    let units: BTreeSet<(String, String)> = index::stages(work_dir)
        .into_iter()
        .flat_map(|stage| {
            child_tokens(work_dir, None, &stage)
                .into_iter()
                .filter(|child| !child.reported)
                .map(move |child| (stage.clone(), child.unit_id))
        })
        .collect();
    units.len() as u64
}

/// NS2, completeness: the thread ids of the rollouts of `thread`'s session tree that
/// are neither `thread` nor in `children`. A rollout belongs to the tree when the
/// `session_id` of its first row equals `thread`. `None`: it cannot tell (the rollout
/// of `thread` is missing, or its first row does not name `thread` as its session),
/// which fails the gate. `since`: when the worker started; it only bounds the walk.
pub fn foreign_rollouts(
    codex_sessions_root: Option<&Path>,
    since: DateTime<Utc>,
    thread: &str,
    children: &[String],
) -> Option<Vec<String>> {
    // A rollout's name carries local time without an offset, so its date can be
    // a day off `since`.
    let oldest = (since - Duration::hours(24)).date_naive();
    let mut own_found = false;
    let mut foreign = BTreeSet::new();
    for path in rollout_files(codex_sessions_root) {
        let Some(id) = rollout_thread_id(&path) else {
            continue;
        };
        if rollout_date(&path).is_some_and(|date| date < oldest)
            || first_row_session(&path).as_deref() != Some(thread)
        {
            continue;
        }
        if id == thread {
            own_found = true;
        } else if !children.iter().any(|child| child == id) {
            foreign.insert(id.to_owned());
        }
    }
    own_found.then(|| foreign.into_iter().collect())
}

/// The date in a rollout's file name; `None` when it is no calendar date.
fn rollout_date(path: &Path) -> Option<NaiveDate> {
    let name = path.file_name()?.to_str()?.strip_prefix("rollout-")?;
    NaiveDate::parse_from_str(name.get(..10)?, "%Y-%m-%d").ok()
}

/// The `session_id` of the rollout at `path`: the root thread of its session
/// tree. `None` when the first row is unreadable, is no `session_meta` or names
/// no session.
fn first_row_session(path: &Path) -> Option<String> {
    let mut reader = BufReader::new(open_read_no_follow(path).ok()?);
    let mut line = Vec::new();
    let (_, cut) = next_line(&mut reader, &mut line, MAX_LINE_BYTES).ok()??;
    if cut {
        return None;
    }
    let row: Value = serde_json::from_slice(&line).ok()?;
    if row["type"].as_str() != Some("session_meta") {
        return None;
    }
    row["payload"]["session_id"].as_str().map(str::to_owned)
}

/// Every child of every native invocation of `stage_id` under `work_root`; a
/// Codex thread is listed once, and not at all when it is a worker's own.
/// `codex_sessions_root`: as `tokens::discover` takes it.
pub fn child_tokens(
    work_root: &Path,
    codex_sessions_root: Option<&Path>,
    stage_id: &str,
) -> Vec<ChildTokens> {
    let units = readable_units(work_root, stage_id);
    if units.iter().all(|unit| unit.children.is_empty()) {
        return Vec::new();
    }
    let records = index::load_stage(work_root, stage_id);
    // A thread id keeps its first claim, a worker's before any child's, as in
    // `tokens::discover`.
    let workers: BTreeSet<String> = index::threads_in(&records)
        .into_iter()
        .map(|thread| thread.thread_id)
        .collect();
    let mut claimed = workers.clone();
    let mut threads = child_threads_in(&units);
    threads.retain(|thread| claimed.insert(thread.thread_id.clone()));
    let rollouts = read_rollouts(stage_id, threads, codex_sessions_root);
    let usage = index::usage_in(&records);
    let mut counted = workers;
    let mut found = Vec::new();
    for unit in &units {
        for child in &unit.children {
            if unit.manifest.provider == Provider::Codex && !counted.insert(child.id.clone()) {
                continue;
            }
            let (reported, total, replayed_rows) = match unit.manifest.provider {
                Provider::Codex => codex_figures(&rollouts, &child.id),
                Provider::Agy => agy_figures(&usage, &unit.manifest.invocation_id, &child.id),
            };
            found.push(ChildTokens {
                unit_id: unit.manifest.unit_id.clone(),
                child_id: child.id.clone(),
                reported,
                total,
                replayed_rows,
            });
        }
    }
    found
}

/// The sources of `children` of `stage_id` whose rollout exists, found in one
/// walk of the sessions root; no walk when there are none.
fn child_sources(
    stage_id: &str,
    children: Vec<NativeThread>,
    sessions_root: Option<&Path>,
) -> Vec<Source> {
    let children: Vec<StageThread> = children
        .into_iter()
        .map(|thread| StageThread::child(stage_id, thread))
        .collect();
    let mut threads = BTreeMap::new();
    resolve_threads(&mut threads, &children, sessions_root, 0);
    children
        .into_iter()
        .filter_map(|thread| codex_source(thread, &threads))
        .collect()
}

/// The rollouts of `children` read whole by the live flow's reader, by agent key.
fn read_rollouts(
    stage_id: &str,
    children: Vec<NativeThread>,
    codex_sessions_root: Option<&Path>,
) -> BTreeMap<String, AgentState> {
    let sources = child_sources(stage_id, children, codex_sessions_root);
    let mut read = Checkpoint::empty();
    // A rollout that cannot be read to its end keeps the figures read before.
    let (_, failure) = read_sources(
        &mut read,
        &sources,
        &AtomicBool::new(false),
        LastLine::Count,
    );
    if let Some(failure) = failure {
        tracing::warn!("child tokens of stage {stage_id}: {failure}");
    }
    read.stages.remove(stage_id).unwrap_or_default()
}

/// Whether the child's rollout holds a counted row, the tokens counted, and the
/// rows it replays.
fn codex_figures(rollouts: &BTreeMap<String, AgentState>, child: &str) -> (bool, u64, usize) {
    rollouts
        .get(&format!("{CODEX_PREFIX}{child}"))
        .map_or((false, 0, 0), |agent| {
            // `first_seen` is set by the first row that counts tokens, so a row that
            // only repeats the replayed totals leaves the child unreported.
            (
                agent.first_seen.is_some(),
                sum(&agent.total),
                agent.replayed_rows,
            )
        })
}

/// As [`codex_figures`], over the `Usage` events of `invocation` that name the child.
fn agy_figures(usage: &[NativeUsage], invocation: &str, child: &str) -> (bool, u64, usize) {
    let mut reported = false;
    let mut total = TokenUsage::default();
    let rows = usage
        .iter()
        .filter(|row| row.invocation_id == invocation && row.child.as_deref() == Some(child));
    for row in rows {
        reported = true;
        // The thought count is part of `output`.
        total.add(&TokenUsage {
            input: row.input,
            cache_write: row.cache_write,
            cache_read: row.cache_read,
            output: row.output,
        });
    }
    (reported, sum(&total), 0)
}

fn sum(usage: &TokenUsage) -> u64 {
    usage.fresh().saturating_add(usage.cache_read)
}

#[cfg(test)]
#[path = "children_tests.rs"]
mod tests;
