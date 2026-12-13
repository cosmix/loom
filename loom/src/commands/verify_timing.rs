//! Timing rules for `loom check` in a stage's lead session.
//!
//! A standard stage refuses every selection except `--at-base` while a
//! non-reviewer worker the session started is out. Its one full check runs
//! alongside the final review. Once a well-formed unscoped round is recorded,
//! the stage refuses a full check and `loom stage complete` owns the final gate.
//!
//! An integration-verify stage refuses only a full check while a worker or
//! reviewer is out. When the review gate covers the stage, a full check also
//! requires a well-formed unscoped round and no open findings. A `minor`
//! finding in a new round is recorded as a suggestion, so it never counts as
//! open.
//!
//! A full check that needs the round store refuses with the read error if
//! the store is unreadable. The read is safe inside a session because
//! `reviews` is a state read directory and the read takes no lock and creates
//! nothing. `--force` overrides every timing refusal. These rules never refuse
//! `--static` or a call that joins its own pending request.
//!
//! The worker evidence is `starts.jsonl` against `lifecycle.jsonl` of the
//! stage's subagent ledgers, plus the native Codex workers `native_worker::gate`
//! reads. A worker whose own transcript records its `SubagentHandback` call
//! counts as returned even when its stop event was dropped. In a version 2
//! stage a reviewer's handback counts only once a review round since its latest
//! start is recorded, or its findings would pass unseen: a session that cannot
//! write the store keeps listing it. The next subagent start and the relay of a
//! check request both record the round, and `loom check <stage> --criterion <n>`
//! is never refused for a reviewer, so it sends that request. `--force` is for a
//! worker whose evidence is unreadable or whose round cannot be recorded.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;

use super::CheckSelection;
use crate::commands::hook::review_harvest::{recorded_since_start, sweep_handed_back_reviewers};
use crate::host_verify::history::acceptance_index;
use crate::host_verify::{CriterionOutcome, JobState};
use crate::models::session::SessionType;
use crate::models::stage::{Stage, StageType};
use crate::native_worker::gate::ensure_no_native_workers;
use crate::provider_data::ledger::json_lines;
use crate::relay::emit::RelayContext;
use crate::subagent_lifecycle::claude_running::{
    started_workers, worker_handed_back, StartedWorker,
};
use crate::subagent_lifecycle::{LifecycleRecord, LifecycleState, WorkerIdentity};
use crate::verify::review::gate::{self, REVIEWER_AGENT_TYPE};
use crate::verify::review::store;

/// The exit code of a timing refusal; 0, 1 and 4 are the check's own.
pub(super) const REFUSED_EXIT: i32 = 3;

const FULL_PASSED: &str = "Next: these passes are stored for this tree. Do not run loom check \
     again. Fix review findings if any, then loom stage commit and loom stage complete, which \
     verifies every criterion: it runs again what a change since this check can affect and, in a \
     version 2 plan, keeps the test passes the impact-selected tests vouch for.";

const SELECTION_PASSED: &str = "Next: selected criteria pass. Do not run a full loom check; \
     continue to the re-review, then loom stage commit and loom stage complete.";

const IV_FULL_PASSED: &str = "Next: the full gate passed on this tree. Run \
     loom check <stage> --static, then loom stage commit and loom stage complete, which \
     verifies every criterion; its pass cache answers an unchanged tree.";

const IV_SELECTION_PASSED: &str = "Next: selected criteria pass. Run the full loom check once, \
     after every reviewer and worker has returned and the review holds no open finding; \
     then loom stage commit and loom stage complete.";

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
    let (stage_id, session_id) = (stage.id.as_str(), context.session_id.as_str());
    if kind == Kind::IntegrationVerify {
        if !matches!(selection, CheckSelection::All) {
            return None;
        }
        return worker_refusal(work_dir, stage_id, session_id)
            .or_else(|| reviewer_refusal(stage, work_dir, session_id))
            .or_else(|| iv_review_refusal(stage, work_dir));
    }
    // A run at the base commit never touches the worktree a worker edits.
    if !matches!(selection, CheckSelection::AtBase(_)) {
        if let Some(text) = worker_refusal(work_dir, stage_id, session_id) {
            return Some(text);
        }
    }
    if matches!(selection, CheckSelection::All) {
        return rounds_refusal(work_dir, stage_id);
    }
    None
}

fn rounds_refusal(work_dir: &Path, stage_id: &str) -> Option<String> {
    match store::has_unscoped_round(work_dir, stage_id) {
        Ok(false) => None,
        Ok(true) => Some(format!(
            "loom check refused: a review round is recorded for stage '{stage_id}', so the full \
             gate now belongs to `loom stage complete {stage_id}`. It verifies every criterion \
             on the final tree. Re-check only the criteria that failed: loom check {stage_id} \
             --criterion <n>. Rounds left from an earlier attempt of this stage are the case for \
             --force."
        )),
        Err(error) => Some(unreadable_text(stage_id, &error)),
    }
}

fn unreadable_text(stage_id: &str, error: &anyhow::Error) -> String {
    let reason = crate::utils::text::single_line(&format!("{error:#}"));
    format!(
        "loom check refused: the review rounds of stage '{stage_id}' cannot be read ({reason}), \
         so loom cannot tell whether this tree already had its one full gate. loom stage review \
         status {stage_id} shows the same error; if the record is damaged, rerun with --force."
    )
}

/// The refusal of an integration-verify full check while its review is not
/// clean, or `None`. Only a stage the completion's review gate covers needs a
/// round, so the check never demands one the completion does not. The round's
/// fingerprint is not compared: the completion's review gate owns freshness.
fn iv_review_refusal(stage: &Stage, work_dir: &Path) -> Option<String> {
    if !gate::covers(stage) {
        return None;
    }
    let id = stage.id.as_str();
    match store::has_unscoped_round(work_dir, id) {
        Ok(false) => {
            return Some(format!(
                "loom check refused: no review round is recorded for stage '{id}'. An \
                 integration-verify stage runs its full gate once, after a review round has returned \
                 with no open finding, so it runs on the tree the completion verifies. Until then: \
                 loom check {id} --static, and loom check {id} --criterion <n> for a criterion a fix \
                 needs proved. If the plan runs no review, rerun with --force."
            ));
        }
        Err(error) => return Some(unreadable_text(id, &error)),
        Ok(true) => {}
    }
    let open = match store::open_findings(work_dir, id) {
        Ok(open) => open,
        Err(error) => return Some(unreadable_text(id, &error)),
    };
    if open.is_empty() {
        return None;
    }
    const LISTED: usize = 10;
    let mut ids: Vec<String> = open.iter().take(LISTED).map(|f| f.id.clone()).collect();
    if open.len() > LISTED {
        ids.push(format!("and {} more", open.len() - LISTED));
    }
    Some(format!(
        "loom check refused: {} finding(s) of stage '{id}' are open: {}. The fix round changes \
         the tree, so a full gate now would run again. Fix or dispute each finding, get the \
         re-review that lists them resolved, then run the full gate. Until then: loom check {id} \
         --static, and loom check {id} --criterion <n>. If every open finding is under a filed \
         dispute, rerun with --force.",
        open.len(),
        ids.join(", ")
    ))
}

fn worker_refusal(work_dir: &Path, stage_id: &str, session_id: &str) -> Option<String> {
    let workers = outstanding_workers(work_dir, stage_id, session_id);
    let native = ensure_no_native_workers(work_dir, stage_id).err();
    if workers.is_empty() && native.is_none() {
        return None;
    }
    let mut text = String::from("loom check refused: a worker of this session has not returned.");
    for (agent_type, agent_id) in &workers {
        let _ = write!(text, "\n  {agent_type} {agent_id}");
    }
    if let Some(error) = native {
        let _ = write!(text, "\n  {error}");
    }
    text.push_str(
        "\nA check on a tree a worker is still editing is void when the worker returns. Wait for \
         every worker (loom subagents watch), then run loom check again. If a named worker has \
         in fact returned, rerun with --force.",
    );
    Some(text)
}

/// The refusal of an integration-verify full check while a reviewer of the
/// session is out, or `None`. Parallel reviewers each record a round, so a clean
/// first round does not mean the review is over.
fn reviewer_refusal(stage: &Stage, work_dir: &Path, session_id: &str) -> Option<String> {
    let stage_id = stage.id.as_str();
    // Only a version 2 stage records rounds. An unreadable store records
    // nothing, so its reviewers stay listed.
    let rounds = (stage.plan_version == 2).then(|| {
        sweep_handed_back_reviewers(work_dir, stage_id, session_id);
        store::load_rounds(work_dir, stage_id).unwrap_or_default()
    });
    let mut reviewers = workers_out(work_dir, stage_id, session_id, |worker| {
        rounds
            .as_ref()
            .is_none_or(|rounds| recorded_since_start(rounds, worker))
            && worker_handed_back(worker)
    });
    reviewers.retain(|(agent_type, _)| agent_type == REVIEWER_AGENT_TYPE);
    if reviewers.is_empty() {
        return None;
    }
    let mut text = String::from("loom check refused: a reviewer of this session has not returned.");
    for (agent_type, agent_id) in &reviewers {
        let _ = write!(text, "\n  {agent_type} {agent_id}");
    }
    let _ = write!(
        text,
        "\nAn integration-verify stage runs its full gate after the review round has returned \
         with no open finding. Wait for every reviewer (loom subagents watch), then run loom \
         check again. A reviewer that handed back with no recorded review round is listed too: \
         loom check {stage_id} --criterion <n> is not refused and records the round when it \
         relays, so run that, then the full check. --force also skips the open-findings gate: \
         keep it for a reviewer that has returned but whose evidence cannot be read, or whose \
         round cannot be recorded."
    );
    Some(text)
}

/// The unreturned workers other than reviewers. A reviewer may be out: the one
/// full check runs beside the review.
fn outstanding_workers(work_dir: &Path, stage_id: &str, session_id: &str) -> Vec<(String, String)> {
    let mut workers = unreturned_workers(work_dir, stage_id, session_id);
    workers.retain(|(agent_type, _)| agent_type != REVIEWER_AGENT_TYPE);
    workers
}

/// `(agent type, agent id)` of each worker this session started that has no
/// recorded stop and has not handed back, in start order.
pub(crate) fn unreturned_workers(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
) -> Vec<(String, String)> {
    workers_out(work_dir, stage_id, session_id, worker_handed_back)
}

/// [`unreturned_workers`], with `done` deciding which workers that have no
/// recorded stop are no longer out.
fn workers_out(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    done: impl Fn(&StartedWorker) -> bool,
) -> Vec<(String, String)> {
    let dir = work_dir.join("subagents").join(stage_id);
    let returned = returned_agents(&dir.join("lifecycle.jsonl"), stage_id, session_id);
    let mut seen = HashSet::new();
    started_workers(work_dir, stage_id, session_id)
        .into_iter()
        .filter(|worker| !returned.contains(&worker.agent_id) && !done(worker))
        .filter(|worker| seen.insert(worker.agent_id.clone()))
        .map(|worker| (worker.agent_type, worker.agent_id))
        .collect()
}

/// Ids of the Claude subagents of this session whose stop the lifecycle
/// journal records.
fn returned_agents(journal: &Path, stage_id: &str, session_id: &str) -> HashSet<String> {
    json_lines(journal)
        .into_iter()
        .filter_map(|row| serde_json::from_value::<LifecycleRecord>(row).ok())
        .filter(|record| record.state == LifecycleState::Completed)
        .filter_map(|record| match record.identity {
            WorkerIdentity::ClaudeSubagent {
                stage_id: stage,
                loom_session_id: session,
                agent_id,
                ..
            } if stage == stage_id && session == session_id => Some(agent_id),
            _ => None,
        })
        .collect()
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
        (CheckSelection::Criteria(_), true) if iv => Some(IV_SELECTION_PASSED.to_string()),
        (CheckSelection::All, true) => Some(FULL_PASSED.to_string()),
        (CheckSelection::Criteria(_), true) => Some(SELECTION_PASSED.to_string()),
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
    let mut commands = Vec::new();
    if !indices.is_empty() {
        let flags: String = indices
            .iter()
            .map(|index| format!(" --criterion {index}"))
            .collect();
        commands.push(format!("loom check {stage_id}{flags}"));
    }
    if failed().any(|outcome| outcome.label.starts_with("contract")) {
        commands.push(format!("loom check {stage_id} --contracts"));
    }
    let head = "Next: give every failed criterion and every review finding to ONE fix worker.";
    if commands.is_empty() {
        return format!(
            "{head} Then continue to the re-review: loom stage complete re-runs the \
             goal-backward checks."
        );
    }
    format!("{head} After it returns, run: {}", commands.join("; "))
}

#[cfg(test)]
#[path = "verify_timing_iv_tests.rs"]
mod iv_tests;
#[cfg(test)]
#[path = "verify_timing_tests.rs"]
mod tests;
