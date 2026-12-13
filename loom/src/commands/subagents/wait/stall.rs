//! Hung-worker detection for the bounded wait.
//!
//! The lifecycle journal only ever reports what a worker wrote about itself, so
//! a Claude subagent that dies mid-turn -- its process vanishes with no
//! `SubagentStop` record -- stays `Active` forever and the wait sits until its
//! own deadline with nothing to say. This module supplies the missing evidence
//! from transcript growth.
//!
//! A native Codex worker is read from its own record by `native::outcome_for`,
//! which also decides its stall; this module never sees one.
//!
//! A recorded `SubagentHandback` call is terminal evidence the worker wrote
//! itself. `detect` returns [`WorkerOutcome::Succeeded`] for a handback.
//! A transcript that stops growing provides weaker evidence and can yield
//! [`WorkerOutcome::Stalled`] (exit 6).
//!
//! Diagnostic tool-wait classification does not time out. Watch independently
//! treats ordinary tool waits beyond the budget and Bash waits beyond the
//! greater of the budget or the floor as stalled. Agent/Task waits are exempt;
//! none of these heuristics proves that a worker is dead.

use std::path::Path;
use std::time::Duration;

use crate::agent_state::{stall_reason, transcript_handed_back};
use crate::subagent_lifecycle::{WorkerIdentity, WorkerOutcome};

use super::super::classify::{
    analyze_with_evidence_at_ceiling, resolve_subagent_ceiling, DEFAULT_DONE_DEBOUNCE_SECS,
};
use super::model::{BoundWorker, WaitIdentity};

/// Return `Succeeded` for a handed-back worker, `Stalled` for a hung worker,
/// or `None` otherwise.
pub(super) fn detect(
    worker: &BoundWorker,
    work_dir: &Path,
    budget: Duration,
) -> Option<WorkerOutcome> {
    match worker.lifecycle_identity.as_ref() {
        Some(WorkerIdentity::ClaudeSubagent {
            agent_id,
            transcript_path,
            ..
        }) => {
            if transcript_handed_back(transcript_path) {
                return Some(WorkerOutcome::Succeeded);
            }
            claude_stall(transcript_path, agent_id, work_dir, budget)
                .map(|detail| WorkerOutcome::Stalled(format!("claude worker {agent_id}: {detail}")))
        }
        Some(WorkerIdentity::ClaudeTeammate { .. }) | None => None,
    }
}

/// Join every stalled worker's name and detail for one terminal wait result.
pub(super) fn stalled_detail(
    identity: &WaitIdentity,
    outcomes: &[WorkerOutcome],
) -> Option<String> {
    let stalled: Vec<_> = identity
        .workers
        .iter()
        .zip(outcomes)
        .filter_map(|(worker, outcome)| match outcome {
            WorkerOutcome::Stalled(reason) => Some(format!(
                "{} stalled: {reason}",
                super::engine::worker_name(worker)
            )),
            _ => None,
        })
        .collect();
    (!stalled.is_empty()).then(|| stalled.join("; "))
}

/// Read a Claude subagent's transcript and apply the stall rules to it.
///
/// An unreadable transcript yields `None`: a file loom cannot read is not
/// evidence that the agent behind it stopped working.
fn claude_stall(
    transcript: &Path,
    agent_id: &str,
    work_dir: &Path,
    budget: Duration,
) -> Option<String> {
    let summary = analyze_with_evidence_at_ceiling(
        transcript,
        agent_id.to_owned(),
        DEFAULT_DONE_DEBOUNCE_SECS,
        Some(work_dir),
        resolve_subagent_ceiling(Some(work_dir)),
        None,
    )
    .ok()?;
    stall_reason(
        summary.state,
        summary.idle_secs,
        summary.last_tool.as_deref(),
        budget_secs(budget),
    )
}

/// Idle time is measured in whole seconds as a signed count, so the budget is
/// compared in the same units; a budget too large to represent never fires.
fn budget_secs(budget: Duration) -> i64 {
    i64::try_from(budget.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
#[path = "stall_tests.rs"]
mod tests;
