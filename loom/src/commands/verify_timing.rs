//! Timing rule for `loom check` in a stage's lead session.
//!
//! One refusal: a writing worker or the stage's contract writer is out (read through
//! `host_verify::submit::quiet::tree_writers`; read-only agents never count). A
//! check on a tree a worker is still editing is void when the worker returns.
//! A standard stage refuses every selection except `--at-base`; an
//! integration-verify stage refuses only a full check. `--force` overrides the
//! refusal. `--static` and a call that joins its own pending request are never
//! refused. A repeated check on an unchanged tree returns its recorded result,
//! so no round or review state refuses it.
//!
//! After a finished check, [`next_step`] names the next command.

use std::fmt::Write as _;
use std::path::Path;

use super::CheckSelection;
use crate::host_verify::history::acceptance_index;
use crate::host_verify::submit::quiet::{tree_writers, workers_out};
use crate::host_verify::{CriterionOutcome, JobState};
use crate::models::session::SessionType;
use crate::models::stage::{Stage, StageType};
use crate::relay::emit::RelayContext;
use crate::subagent_lifecycle::claude_running::worker_handed_back;

/// The exit code of a timing refusal; 0, 1 and 4 are the check's own.
pub(super) const REFUSED_EXIT: i32 = 3;

const FULL_PASSED: &str = "Next: the gate passed on this tree. While the tree is unchanged, loom \
     check returns this result and runs nothing. Then loom stage \
     commit and loom stage complete, which verifies every criterion from the recorded results: a \
     check that passed is held, one that failed or has no result runs again, and the completion \
     checks run on the committed tree.";

const SELECTION_PASSED: &str = "Next: selected criteria pass. Run loom check <stage> --static, \
     then loom stage commit and loom stage complete.";

const IV_FULL_PASSED: &str = "Next: the full gate passed on this tree. Run \
     loom check <stage> --static, then loom stage commit and loom stage complete, which \
     runs every criterion once more on the committed tree unless a run that executed every \
     criterion already passed on that exact commit and tree.";

/// The stage kinds the timing rules cover.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Standard,
    IntegrationVerify,
}

/// The timing rules that apply: the lead session of a standard or
/// integration-verify stage. Knowledge and the other stage types, and
/// merge-resolver and similar sessions, run `loom check` unrestricted.
fn applies(context: &RelayContext, stage: &Stage) -> Option<Kind> {
    let lead = context
        .session_type
        .as_deref()
        .is_some_and(|session_type| session_type == SessionType::Stage.to_string());
    match stage.stage_type {
        StageType::Standard if lead => Some(Kind::Standard),
        StageType::IntegrationVerify if lead => Some(Kind::IntegrationVerify),
        _ => None,
    }
}

/// The refusal text of a request for `selection`, or `None` when the check may
/// run: a session outside the timing rules, `force`, and a call that joins its
/// own pending request (`joins_pending`, asked last as it reads the tree) are
/// never refused, so a result can always be collected.
pub(super) fn refusal(
    context: &RelayContext,
    stage: &Stage,
    work_dir: &Path,
    (selection, force): (&CheckSelection, bool),
    joins_pending: impl FnOnce() -> bool,
) -> Option<String> {
    let kind = applies(context, stage)?;
    if force || joins_pending() {
        return None;
    }
    let covered = match kind {
        Kind::IntegrationVerify => matches!(selection, CheckSelection::All),
        // A run at the base commit never touches the worktree a worker edits.
        Kind::Standard => !matches!(selection, CheckSelection::AtBase(_)),
    };
    if !covered {
        return None;
    }
    worker_refusal(work_dir, stage.id.as_str(), context.session_id.as_str())
}

pub(super) fn worker_refusal(work_dir: &Path, stage_id: &str, session_id: &str) -> Option<String> {
    let writers = tree_writers(work_dir, stage_id, session_id);
    if !writers.writing() {
        return None;
    }
    let mut text = String::from("loom check refused: a worker of this session has not returned.");
    for (agent_type, agent_id) in &writers.out {
        let _ = write!(text, "\n  {agent_type} {agent_id}");
    }
    if let Some(id) = &writers.contract_writer {
        let _ = write!(
            text,
            "\n  contract writer {id}: the session that writes this stage's contract tests is still working"
        );
    }
    if let Some(blocker) = &writers.native {
        let _ = write!(text, "\n  {blocker}");
    }
    for id in &writers.queued {
        let _ = write!(text, "\n  queued unit {id}");
    }
    if writers.out.is_empty() && writers.native.is_none() && writers.contract_writer.is_none() {
        text.push_str(
            "\nThese units are queued for this stage and have not returned: the gate runs when \
             the queue has drained (loom subagents watch --queue). --force checks the tree as it \
             stands, while a queued unit may still write it.",
        );
        return Some(text);
    }
    if writers.contract_writer.is_some() {
        text.push_str(
            "\nThe contract writer ends when the contracts are frozen; a check before then \
             runs against a tree it can still change.",
        );
    }
    text.push_str(
        "\nA check on a tree a worker is still editing is void when the worker returns. Wait for \
         every worker (loom subagents watch), then run loom check again. If a named worker has \
         in fact returned, rerun with --force.",
    );
    Some(text)
}

/// `(agent type, agent id)` of each worker this session started that has no
/// recorded stop since its latest start and has not handed back, in start
/// order. A handed-back worker counts as returned even when its stop event
/// was dropped.
pub(crate) fn unreturned_workers(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
) -> Vec<(String, String)> {
    workers_out(work_dir, stage_id, session_id, worker_handed_back)
}

/// The line that follows a finished check of `selection`, or `None` outside
/// the timing rules, for a run that is not a full or `--criterion` one, and
/// for a job that did not decide.
pub(super) fn next_step(
    (context, stage): (&RelayContext, &Stage),
    selection: &CheckSelection,
    state: JobState,
    outcomes: &[CriterionOutcome],
) -> Option<String> {
    let kind = applies(context, stage)?;
    let stage_id = stage.id.as_str();
    let passed = match state {
        JobState::Passed => true,
        JobState::Failed => false,
        _ => return None,
    };
    let iv = kind == Kind::IntegrationVerify;
    match (selection, passed) {
        (CheckSelection::All, true) if iv => Some(IV_FULL_PASSED.replace("<stage>", stage_id)),
        (CheckSelection::All, true) => Some(FULL_PASSED.to_string()),
        (CheckSelection::Criteria(_), true) => Some(SELECTION_PASSED.replace("<stage>", stage_id)),
        (CheckSelection::All | CheckSelection::Criteria(_), false) => {
            Some(failed_step(stage_id, selection, outcomes))
        }
        _ => None,
    }
}

fn failed_step(
    stage_id: &str,
    selection: &CheckSelection,
    outcomes: &[CriterionOutcome],
) -> String {
    let failed = || outcomes.iter().filter(|outcome| !outcome.passed);
    let mut indices: Vec<usize> = failed()
        .filter_map(|outcome| acceptance_index(&outcome.label))
        .collect();
    if let CheckSelection::Criteria(selected) = selection {
        // A job that failed with no outcome names no criterion: re-run them all.
        if outcomes.is_empty() {
            indices.clone_from(selected);
        }
    }
    let rerun =
        !indices.is_empty() || failed().any(|outcome| outcome.label.starts_with("contract"));
    let head = "Next: give every failed criterion and every review finding to ONE fix worker.";
    if !rerun {
        return format!(
            "{head} Then continue to the re-review: loom stage complete re-runs the \
             goal-backward checks."
        );
    }
    format!(
        "{head} Re-review until clean; then only the failed checks \
         run; read it with: loom check {stage_id}"
    )
}

#[cfg(test)]
#[path = "verify_timing_iv_tests.rs"]
mod iv_tests;
#[cfg(test)]
#[path = "verify_timing_tests.rs"]
mod tests;
