//! Claude subagent liveness from starts, stops and worker transcripts.
//!
//! The lifecycle journal records a subagent only when it stops. For starts
//! without a matching stop, the worker's transcript can show continued work
//! or a terminal handback.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde_json::Value;

use super::model::{LifecycleRecord, WorkerIdentity};
use super::store::LifecycleIndex;
use crate::agent_state::{transcript_handed_back, TranscriptIdentity};
use crate::models::stage::DEFAULT_HUNG_TIMEOUT_SECS;
use crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER;
use crate::provider_data::ledger::json_lines;

/// How long a start with no stop record and no transcript growth counts as
/// running. Each transcript write restarts the silence bound so a crashed
/// worker eventually releases the session.
///
/// Revisit if a subagent that loops forever is reported: its transcript keeps
/// growing and holds the session, so add an absolute cap then; its context
/// ceiling ends it today.
pub(crate) fn unpaired_start_bound(work_dir: &Path, stage_id: &str) -> Duration {
    let timeout = crate::fs::stage_store::load_stage(stage_id, work_dir)
        .map_or(DEFAULT_HUNG_TIMEOUT_SECS, |stage| {
            stage.effective_subagent_timeout_secs()
        });
    let secs = timeout.saturating_mul(STALL_ESCALATION_MULTIPLIER);
    Duration::seconds(i64::try_from(secs).unwrap_or(i64::MAX / 1_000))
}

pub(crate) struct StartedWorker {
    pub agent_type: String,
    pub agent_id: String,
    pub parent_session_id: String,
    pub started: DateTime<Utc>,
    pub transcript: Option<PathBuf>,
}

/// One worker per parent and agent id, in order of first appearance.
pub(crate) fn started_workers(
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
) -> Vec<StartedWorker> {
    let path = work_dir
        .join("subagents")
        .join(stage_id)
        .join("starts.jsonl");
    let mut workers: Vec<StartedWorker> = Vec::new();
    let mut positions = HashMap::new();
    for row in json_lines(&path) {
        let Some(worker) = start_row(&row, stage_id, loom_session_id) else {
            continue;
        };
        let key = (worker.parent_session_id.clone(), worker.agent_id.clone());
        let position = *positions.entry(key).or_insert(workers.len());
        if let Some(previous) = workers.get_mut(position) {
            if worker.started >= previous.started {
                previous.started = worker.started;
                previous.transcript = worker.transcript;
            }
        } else {
            workers.push(worker);
        }
    }
    workers
}

fn start_row(row: &Value, stage_id: &str, loom_session_id: &str) -> Option<StartedWorker> {
    let text = |key: &str| row.get(key)?.as_str().filter(|value| !value.is_empty());
    if text("stage_id")? != stage_id || text("loom_session_id")? != loom_session_id {
        return None;
    }
    let started = DateTime::parse_from_rfc3339(text("ts")?).ok()?;
    Some(StartedWorker {
        agent_type: match row.get("agent_type") {
            Some(value) => value.as_str()?.to_owned(),
            None => String::new(),
        },
        agent_id: text("agent_id")?.to_owned(),
        parent_session_id: text("parent_session_id")?.to_owned(),
        started: started.with_timezone(&Utc),
        transcript: text("worker_transcript_path").map(PathBuf::from),
    })
}

/// Validate the ledger path and both identity fields before any filesystem access.
pub(crate) fn proven_transcript(worker: &StartedWorker) -> Option<&Path> {
    proven_path(
        worker.transcript.as_deref()?,
        &worker.parent_session_id,
        &worker.agent_id,
    )
}

/// `path` when it is absolute, has no `..`, ends in `.jsonl` and names this
/// parent session and agent id (`TranscriptIdentity::from_path`). Touches no file.
pub(crate) fn proven_path<'a>(
    path: &'a Path,
    parent_session_id: &str,
    agent_id: &str,
) -> Option<&'a Path> {
    if !path.is_absolute()
        || path.components().any(|part| part == Component::ParentDir)
        || path.extension().and_then(|ext| ext.to_str()) != Some("jsonl")
    {
        return None;
    }
    let identity = TranscriptIdentity::from_path(path).ok()?;
    (identity.parent_session_id == parent_session_id && identity.agent_id == agent_id)
        .then_some(path)
}

pub(crate) fn worker_handed_back(worker: &StartedWorker) -> bool {
    proven_transcript(worker).is_some_and(transcript_handed_back)
}

/// A recent start or transcript write keeps a worker running until it stops
/// or hands back.
pub(crate) fn claude_start_running(
    index: &LifecycleIndex,
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
    now: DateTime<Utc>,
    max_age: Duration,
) -> bool {
    started_workers(work_dir, stage_id, loom_session_id)
        .iter()
        .any(|worker| {
            !stopped_since(index.records(), stage_id, loom_session_id, worker)
                && recently_active(worker, now, max_age)
                && !worker_handed_back(worker)
        })
}

/// The transcript is judged without following a symlink: a link is no recent
/// activity, since its target may be any file that keeps changing.
pub(crate) fn recently_active(
    worker: &StartedWorker,
    now: DateTime<Utc>,
    max_age: Duration,
) -> bool {
    now.signed_duration_since(worker.started) <= max_age
        || proven_transcript(worker)
            .and_then(|path| std::fs::symlink_metadata(path).ok())
            .filter(|metadata| !metadata.is_symlink())
            .and_then(|metadata| metadata.modified().ok())
            .map(DateTime::<Utc>::from)
            .is_some_and(|modified| now.signed_duration_since(modified) <= max_age)
}

/// The stage's lifecycle journal rows that parse, in file order.
pub(crate) fn stage_records(work_dir: &Path, stage_id: &str) -> Vec<LifecycleRecord> {
    let dir = work_dir.join("subagents").join(stage_id);
    json_lines(&dir.join("lifecycle.jsonl"))
        .into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
        .collect()
}

/// Whether `worker` stopped since its latest start; see [`first_stop_since`].
pub(crate) fn stopped_since(
    records: &[LifecycleRecord],
    stage_id: &str,
    loom_session_id: &str,
    worker: &StartedWorker,
) -> bool {
    first_stop_since(records, stage_id, loom_session_id, worker).is_some()
}

/// Claude can wake the same agent again. Any stop at or after the latest
/// start counts, including a tie or a stop whose transcript evidence fails.
/// A stop of the same agent id under another parent session never counts.
pub(crate) fn first_stop_since(
    records: &[LifecycleRecord],
    stage_id: &str,
    loom_session_id: &str,
    worker: &StartedWorker,
) -> Option<DateTime<Utc>> {
    let stops = records.iter().filter(|record| {
        record.observed_at >= worker.started
            && matches!(
                &record.identity,
                WorkerIdentity::ClaudeSubagent {
                    stage_id: stage,
                    loom_session_id: session,
                    parent_session_id,
                    agent_id,
                    ..
                } if stage == stage_id
                    && session == loom_session_id
                    && *parent_session_id == worker.parent_session_id
                    && *agent_id == worker.agent_id
            )
    });
    stops.map(|record| record.observed_at).min()
}

#[cfg(test)]
mod contract_tests;

#[cfg(test)]
#[path = "claude_running_tests.rs"]
pub(crate) mod tests;
