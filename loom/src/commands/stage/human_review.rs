//! Human review response for a stage
//!
//! Allows a human to respond to a stage flagged for review via dispute-criteria.
//! Actions: approve (queue a fresh session), force-complete (skip acceptance and
//! land the branch tip), reject (block).

use anyhow::{bail, Context, Result};
use std::path::Path;

use self::budgets::{counts_before_approval, release_budgets};
use super::progressive_complete::{
    branch_work, complete_with_merge, report_recorded_commit, BranchWork, Landing,
};
use crate::fs::stage_admission::lock;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::git::worktree::find_repo_root_from_cwd;
use crate::handoff::completion::content::VerificationSnapshot;
use crate::host_verify::submit::cancel;
use crate::models::session::SessionType;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::native_worker::gate::ensure_no_native_workers;
use crate::orchestrator::adjudication::{
    close_open_disputes_except_locked, lock_stage_dispute_dir,
};
use crate::orchestrator::coherence::live_worker_sessions;
use crate::orchestrator::session_registry::live_sessions_for_stage_of_type;

/// Handle human review response for a stage.
///
/// One of `approve`, `force_complete`, or `reject_reason` must be provided.
/// If none are provided, shows the current review status and available actions.
pub fn human_review(
    stage_id: String,
    approve: bool,
    force_complete: bool,
    reject_reason: Option<String>,
) -> Result<()> {
    let work_dir_buf = crate::commands::common::work_dir_path()?;
    let work_dir: &Path = &work_dir_buf;

    let stage = load_stage(&stage_id, work_dir)?;

    // If no action flag is provided, show current status
    if !approve && !force_complete && reject_reason.is_none() {
        return show_review_status(&stage_id, &stage, work_dir);
    }

    // Verify the stage is in NeedsHumanReview
    if stage.status != StageStatus::NeedsHumanReview {
        bail!(
            "Stage '{}' is in '{}' state. human-review requires NeedsHumanReview.",
            stage_id,
            stage.status
        );
    }

    if approve {
        handle_approve(&stage_id, work_dir)
    } else if force_complete {
        handle_force_complete(&stage_id, work_dir)
    } else if let Some(reason) = reject_reason {
        handle_reject(&stage_id, &reason, work_dir)
    } else {
        unreachable!()
    }
}

/// Show current review status and available actions.
fn show_review_status(stage_id: &str, stage: &Stage, work_dir: &Path) -> Result<()> {
    if stage.status != StageStatus::NeedsHumanReview {
        bail!(
            "Stage '{}' is in '{}' state, not awaiting human review.",
            stage_id,
            stage.status
        );
    }

    println!("{}", review_status_text(stage, work_dir));

    Ok(())
}

/// The review's reason and the actions it accepts, with why approve would be
/// refused while [`refuse_live_writer`] refuses it. That need not be a running
/// agent: a damaged record refuses it too, and waiting never clears that.
fn review_status_text(stage: &Stage, work_dir: &Path) -> String {
    let id = &stage.id;
    let reason = stage.review_reason.as_deref().unwrap_or("(none recorded)");
    let mut text = format!(
        "Stage '{id}' is awaiting human review.\n\n\
         Review reason: {reason}\n\n\
         Available actions:\n  \
         loom stage human-review {id} --approve         Queue a fresh session with every parking budget released\n  \
         loom stage human-review {id} --force-complete  Skip acceptance, record the branch tip and merge it\n  \
         loom stage human-review {id} --reject <reason> Block the stage with a reason"
    );
    if let Err(refusal) = refuse_live_writer(id, work_dir) {
        text.push_str(&format!("\n\napprove is refused for now: {refusal:#}"));
    }
    text
}

/// Approve the review: queue a fresh session with every parking budget
/// released (`budgets::release_budgets` lists each counter and its lever).
///
/// Locks are taken in the order verdict apply uses, so there is no
/// inversion: the stage admission lock (held to the end, so no native worker
/// is admitted while approve runs), the stage's dispute directory, the plan
/// versions (read by `counts_before_approval` and released before the stage
/// lock), then the stage store. An operator `loom stage amend` landing between
/// the count and the transition leaves the amendment baseline one low, which
/// only makes the cap stricter.
///
/// A contract stage reaches NeedsHumanReview by exhausting its contract
/// respawn budget; left spent, the first contract writer the requeued
/// session spawns would end without freezing and re-escalate immediately.
/// Every release runs inside the same locked `update_stage` closure that
/// performs the requeue, after `try_approve_review` re-validates the on-disk
/// status and before the closure returns `Ok`, matching
/// `skip_retry::persist_retry_delta`'s ordering — so a refused transition (the
/// on-disk stage no longer in NeedsHumanReview) writes no baseline and resets
/// no budget, and a failed reset aborts the transition instead of leaving it
/// approved with a still-spent budget. The stage's host job is cancelled only
/// once the requeue stands; a failed cancel never fails the approve.
pub(super) fn handle_approve(stage_id: &str, work_dir: &Path) -> Result<()> {
    let _admission = lock(work_dir, stage_id)?;
    refuse_live_writer(stage_id, work_dir)?;
    let _lifecycle = lock_stage_dispute_dir(&work_dir.join("disputes").join(stage_id))?;
    let counts = counts_before_approval(stage_id, work_dir)?;
    // Disputes left open when the stage escalated would shadow the one the
    // fresh session files. Closing here also repairs a crash between an
    // escalation's status write and its own close. Before the transition, so
    // a crash after it cannot leave a queued stage with stale disputes.
    if load_stage(stage_id, work_dir)?.status == StageStatus::NeedsHumanReview {
        close_open_disputes_except_locked(work_dir, stage_id, None)?;
    }
    update_stage(stage_id, work_dir, |stage| {
        stage.try_approve_review()?;
        release_budgets(stage, work_dir, &counts)
    })?;
    // The requeued stage starts a fresh attempt; a run for the old one has
    // nobody left to report to.
    if let Err(error) = cancel(work_dir, stage_id, "stage approved") {
        eprintln!("Warning: could not cancel the host job of stage '{stage_id}': {error:#}");
    }

    println!(
        "Stage '{stage_id}' approved: queued for a fresh session with every parking budget \
         released."
    );

    Ok(())
}

/// Refuse to approve while a native worker is admitted or unproven, or a live
/// session may still write to the stage's worktree. A worker session would be
/// adopted by the executor, by the same predicate, instead of a fresh one
/// spawning. A merge resolver whose stop could not be proven would run beside
/// the fresh session.
fn refuse_live_writer(stage_id: &str, work_dir: &Path) -> Result<()> {
    ensure_no_native_workers(work_dir, stage_id)?;
    let stage = load_stage(stage_id, work_dir)?;
    let live = live_worker_sessions(work_dir, &stage)?;
    if !live.is_empty() {
        let ids: Vec<&str> = live.iter().map(|session| session.id.as_str()).collect();
        bail!(
            "Stage '{stage_id}' still has live worker session(s) {}; approving would queue the \
             stage onto that agent instead of a fresh session. Run 'loom stage reset {stage_id} \
             --kill-session' to take it down (this also resets the stage), or approve once it \
             has exited.",
            ids.join(", ")
        )
    }
    let resolvers = live_sessions_for_stage_of_type(work_dir, stage_id, SessionType::Merge)?;
    if resolvers.is_empty() {
        return Ok(());
    }
    let ids: Vec<&str> = resolvers
        .iter()
        .map(|session| session.id.as_str())
        .collect();
    bail!(
        "Stage '{stage_id}' still has live merge resolver session(s) {}; approving would start \
         a fresh session in its worktree. Stop it by hand or run 'loom stage reset {stage_id} \
         --kill-session' (this also resets the stage), or approve once it has exited.",
        ids.join(", ")
    )
}

/// Force-complete the review: skip acceptance and finish the stage's normal landing path.
///
/// The operator authorizes the stage branch as it stands: its committed tip
/// is recorded as the completion commit, replacing any earlier one, before
/// the merge. A missing or zero-commit branch is refused, and so is one whose
/// commits beyond the target cannot be counted, since the merge bypass skips
/// the zero-commit guard and would report a merge of nothing.
///
/// The stage stays NeedsHumanReview on disk while it lands, so the daemon's
/// coherence watchdog never sees it Executing with no session and blocks it
/// mid-merge. Each outcome write steps it through Executing to the outcome in
/// one locked update (`Landing::Reviewed`), so a conflict or a blocked merge
/// still takes the legal Executing→MergeConflict/MergeBlocked edges.
///
/// No operator proof guards this command: `human-review` is not relayed and
/// writes the stage file itself. Its authority rests on every session capsule
/// denying writes to the state directory, so a sandboxed agent cannot change
/// the stage file first (`every_session_kind_denies_writes_to_the_state_directory`).
fn handle_force_complete(stage_id: &str, work_dir: &Path) -> Result<()> {
    eprintln!(
        "WARNING: Force-completing stage '{stage_id}' without acceptance criteria verification."
    );

    // Knowledge bootstrap writes in the main checkout and has no stage branch:
    // its one locked write moves NeedsHumanReview straight to Completed.
    let reviewed = load_stage(stage_id, work_dir)?;
    if reviewed.stage_type == StageType::Knowledge {
        #[cfg(test)]
        super::progressive_complete::landing::run_window_probe();
        return super::knowledge_complete::finish_knowledge_stage(&reviewed, None, None, work_dir);
    }

    let cwd = std::env::current_dir().context("Failed to get current directory")?;
    let repo_root = find_repo_root_from_cwd(&cwd).unwrap_or_else(|| cwd.clone());
    let tip = authorized_tip(&reviewed, &repo_root, work_dir)?;
    let mut stage = record_reviewed_tip(stage_id, work_dir, &tip)?;
    report_recorded_commit(stage_id, reviewed.completed_commit.as_deref(), &tip.commit);

    // Progressive merge + completion: Success moves the stage to Completed and
    // triggers dependents; Conflict/Blocked move to the merge state and save,
    // and stay command failures so automation cannot mistake them for a
    // force-completion. The reviewed branch skips the control-path gate.
    complete_with_merge(&mut stage, &repo_root, work_dir, Landing::Reviewed)?;
    println!("Stage '{stage_id}' force-completed and merged successfully.");

    Ok(())
}

/// The committed branch tip the operator authorizes for landing. The merge
/// that follows bypasses the zero-commit guard, so a branch whose commits
/// beyond the target cannot be counted is refused.
fn authorized_tip(
    stage: &Stage,
    repo_root: &Path,
    work_dir: &Path,
) -> Result<VerificationSnapshot> {
    let stage_id = &stage.id;
    match branch_work(stage, repo_root, work_dir)? {
        BranchWork::Committed(snapshot) => Ok(snapshot),
        BranchWork::Missing { branch } => bail!(
            "Refusing to force-complete stage '{stage_id}': branch '{branch}' does not \
             exist, so there is nothing to land."
        ),
        BranchWork::Empty { branch, target } => bail!(
            "Refusing to force-complete stage '{stage_id}': branch '{branch}' has zero \
             commits beyond '{target}', so merging it would land nothing. If its work \
             is already in '{target}', run `loom stage complete {stage_id} --force-unsafe \
             --assume-merged`; otherwise reject or approve the review."
        ),
        BranchWork::Unconfirmed { error, .. } => Err(error.context(format!(
            "Refusing to force-complete stage '{stage_id}': cannot confirm the branch \
             has commits to land"
        ))),
    }
}

/// Record the authorized tip as the completion commit, leaving the stage in
/// NeedsHumanReview: the landing leaves review only in the locked write of
/// its outcome. The tip must still match the branch under the stage lock.
fn record_reviewed_tip(
    stage_id: &str,
    work_dir: &Path,
    tip: &VerificationSnapshot,
) -> Result<Stage> {
    update_stage(stage_id, work_dir, |stage| {
        anyhow::ensure!(
            stage.status == StageStatus::NeedsHumanReview,
            "stage '{stage_id}' is {} instead of awaiting review",
            stage.status
        );
        tip.validate_locked(stage, work_dir)?;
        stage.completed_commit = Some(tip.commit.clone());
        Ok(())
    })
}

/// Reject the review: block the stage with a reason.
fn handle_reject(stage_id: &str, reason: &str, work_dir: &Path) -> Result<()> {
    update_stage(stage_id, work_dir, |stage| {
        stage.try_reject_review(reason.to_string())?;
        stage.close_reason = Some(reason.to_string());
        stage.retire_failure(
            "human review rejected",
            crate::models::stage::IssueDisposition::Rejected,
        );
        Ok(())
    })?;

    println!("Stage '{stage_id}' rejected and blocked.");
    println!("Reason: {reason}");

    Ok(())
}

#[path = "human_review_budgets.rs"]
mod budgets;

#[cfg(test)]
#[path = "human_review_tests.rs"]
mod tests;
