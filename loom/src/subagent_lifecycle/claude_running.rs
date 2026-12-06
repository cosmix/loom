//! Claude subagents that started and have not stopped.
//!
//! The lifecycle journal records a subagent only when it stops, so a running
//! one is invisible there. The start hook's `starts.jsonl` holds the other
//! half: a start with no later stop record is a subagent still working.

use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use serde_json::Value;

use super::model::WorkerIdentity;
use super::store::LifecycleIndex;
use crate::models::stage::DEFAULT_HUNG_TIMEOUT_SECS;
use crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER;
use crate::provider_data::ledger::json_lines;

/// How long a start with no stop record counts as running: the stage's
/// subagent timeout times the multiple at which the monitor calls a silent
/// session dead. A subagent that crashed never sends its stop, so without a
/// bound it would hold the session active forever.
///
/// Revisit if SubagentStart rows gain the worker transcript path, so liveness
/// can use transcript growth instead of age.
pub(crate) fn unpaired_start_bound(work_dir: &Path, stage_id: &str) -> Duration {
    let timeout = crate::fs::stage_store::load_stage(stage_id, work_dir)
        .map_or(DEFAULT_HUNG_TIMEOUT_SECS, |stage| {
            stage.effective_subagent_timeout_secs()
        });
    let secs = timeout.saturating_mul(STALL_ESCALATION_MULTIPLIER);
    Duration::seconds(i64::try_from(secs).unwrap_or(i64::MAX / 1_000))
}

/// True when the session has a `SubagentStart` row, no older than `max_age`,
/// that no journal stop record of the same agent follows.
///
/// Claude Code wakes one agent id again after it stops, so the pairing is by
/// time: the latest start of an agent is running unless a stop record of that
/// agent is at or after it. Both timestamps have one-second precision, so an
/// equal pair counts as stopped. Any stop record proves the stop, whether or
/// not its transcript evidence validates.
pub(crate) fn claude_start_running(
    index: &LifecycleIndex,
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
    now: DateTime<Utc>,
    max_age: Duration,
) -> bool {
    let path = work_dir
        .join("subagents")
        .join(stage_id)
        .join("starts.jsonl");
    let mut latest: HashMap<(String, String), DateTime<Utc>> = HashMap::new();
    for row in json_lines(&path) {
        if let Some((parent, agent, ts)) = start_row(&row, stage_id, loom_session_id) {
            let slot = latest.entry((parent, agent)).or_insert(ts);
            *slot = (*slot).max(ts);
        }
    }
    latest.into_iter().any(|((parent, agent), started)| {
        now.signed_duration_since(started) <= max_age
            && !index.records().iter().any(|record| {
                record.observed_at >= started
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
                            && *parent_session_id == parent
                            && *agent_id == agent
                    )
            })
    })
}

fn start_row(
    row: &Value,
    stage_id: &str,
    loom_session_id: &str,
) -> Option<(String, String, DateTime<Utc>)> {
    let text = |key: &str| row.get(key)?.as_str().filter(|value| !value.is_empty());
    if text("stage_id")? != stage_id || text("loom_session_id")? != loom_session_id {
        return None;
    }
    let started = DateTime::parse_from_rfc3339(text("ts")?).ok()?;
    Some((
        text("parent_session_id")?.to_owned(),
        text("agent_id")?.to_owned(),
        started.with_timezone(&Utc),
    ))
}

#[cfg(test)]
#[path = "claude_running_tests.rs"]
pub(crate) mod tests;
