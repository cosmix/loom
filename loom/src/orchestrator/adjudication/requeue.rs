//! Where a stage goes once a verdict on one of its disputes is applied: back
//! to `Queued`, held in `NeedsAdjudication` while a sibling is unanswered, or
//! held there for the daemon's completion run when the last
//! verdict changed nothing the agent must act on.
//!
//! The completion hold is derived from `NeedsAdjudication` and the dispute
//! records. The stage can keep naming the session that waited for the verdict.
//! The daemon's next sweep can recover the hold from disk after a crash.

use anyhow::Result;
use std::path::Path;

use crate::fs::dispute_lock::lock_stage_dispute_dir_for_daemon;
use crate::fs::session_files::load_session_exact;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::dispute::{applied_marker, dispute_dir, request_file};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::monitor::heartbeat::refresh_for_resume;
use crate::stage_service::dispute_is_orphaned;

use super::{apply_receipt::verdict_receipt, dispute_ids, feedback, is_closed};

fn transition_to_queued(stage: &mut Stage) -> Result<()> {
    let target = StageStatus::Queued;
    // NeedsAdjudication → Queued is a legal edge. Any OTHER status must be
    // left untouched: it means a verdict on an earlier, sibling dispute
    // already moved the stage (e.g. a Reject to NeedsHumanReview), and
    // forcing Queued here would silently erase that escalation.
    if stage.status.can_transition_to(&target) {
        stage.try_transition(target)?;
    } else {
        tracing::warn!(
            target: "loom::adjudication",
            stage = %stage.id,
            status = %stage.status,
            "refusing to force stage to Queued from a non-NeedsAdjudication status",
        );
    }
    Ok(())
}

/// Open disputes of `stage` with no applied outcome: published, not closed,
/// no `applied.marker`, no verdict receipt. A request no filing published is
/// not counted: `job_for_dispute` will never judge it, so holding for it
/// would leave the stage waiting with nothing open. A dispute directory that
/// cannot be listed counts as none, as `dispute_ids` does.
pub(crate) fn unapplied_dispute_count(work_dir: &Path, stage: &Stage) -> usize {
    let root = work_dir.join("disputes");
    dispute_ids(&root.join(&stage.id))
        .into_iter()
        .filter(|id| {
            request_file(&root, &stage.id, *id).exists()
                && !is_closed(&dispute_dir(&root, &stage.id, *id))
                && !applied_marker(&root, &stage.id, *id).exists()
                && !stage
                    .tally
                    .request_receipts
                    .contains_key(&verdict_receipt(*id))
                && !dispute_is_orphaned(stage, *id)
        })
        .count()
}

/// Unapplied disputes other than the one whose verdict is being applied, or
/// `None` when a sibling verdict already escalated the stage to a human.
fn siblings_awaiting_verdict(work_dir: &Path, stage: &Stage) -> Result<Option<usize>> {
    if stage.status == StageStatus::NeedsHumanReview {
        // A Reject verdict on a sibling dispute already escalated this stage;
        // a later Accept/NeedsMoreEvidence verdict must not re-queue over it.
        tracing::warn!(
            target: "loom::adjudication",
            stage = %stage.id,
            "stage already NeedsHumanReview; not re-queueing or holding for remaining disputes",
        );
        return Ok(None);
    }
    let all_unapplied = unapplied_dispute_count(work_dir, stage);
    anyhow::ensure!(
        all_unapplied > 0,
        "no open dispute owns verdict application"
    );
    Ok(Some(all_unapplied - 1))
}

fn hold_while_siblings_remain(stage: &mut Stage, remaining: usize) {
    tracing::info!(
        target: "loom::adjudication",
        stage = %stage.id,
        remaining,
        "holding stage in NeedsAdjudication: unanswered disputes remain",
    );
    if stage.status != StageStatus::NeedsAdjudication {
        stage.force_status_with_reason(
            StageStatus::NeedsAdjudication,
            "unanswered disputes remain after a verdict",
        );
    }
}

/// Re-queue the stage, unless another open dispute has no applied outcome.
///
/// `job_for_dispute` only schedules a dispute whose stage is
/// `NeedsAdjudication`, so the stage must stay there until the LAST
/// unapplied dispute is judged; only that verdict re-queues it. This includes
/// siblings whose verdicts were recorded before the current one was applied.
/// The current dispute is the one open, unapplied entry excluded from count.
pub(super) fn requeue_or_hold_for_remaining_disputes(
    work_dir: &Path,
    stage: &mut Stage,
) -> Result<()> {
    match siblings_awaiting_verdict(work_dir, stage)? {
        None => Ok(()),
        Some(0) => transition_to_queued(stage),
        Some(remaining) => {
            hold_while_siblings_remain(stage, remaining);
            Ok(())
        }
    }
}

/// As [`requeue_or_hold_for_remaining_disputes`], except that the last
/// verdict leaves the stage in `NeedsAdjudication` for the daemon's
/// completion run. It changes no field, so the saved stage differs from the
/// one on disk only by the verdict receipt.
pub(super) fn hold_for_completion_or_remaining_disputes(
    work_dir: &Path,
    stage: &mut Stage,
) -> Result<()> {
    match siblings_awaiting_verdict(work_dir, stage)? {
        None => {}
        Some(0) => tracing::info!(
            target: "loom::adjudication",
            stage = %stage.id,
            "holding stage for the daemon's completion run",
        ),
        Some(remaining) => hold_while_siblings_remain(stage, remaining),
    }
    Ok(())
}

/// A reset can close a dispute without judging it. Require the newest
/// published dispute to carry an applied verdict before treating a named
/// session as one kept for the completion run.
fn settled_by_verdict(work_dir: &Path, stage: &Stage) -> bool {
    let root = work_dir.join("disputes");
    dispute_ids(&root.join(&stage.id))
        .into_iter()
        .filter(|id| {
            request_file(&root, &stage.id, *id).exists() && !dispute_is_orphaned(stage, *id)
        })
        .max()
        .is_some_and(|id| applied_marker(&root, &stage.id, id).exists())
}

/// `NeedsAdjudication` with no unapplied disputes. If the stage names a
/// session, its newest published dispute must carry an applied verdict.
pub(crate) fn is_verdict_held(work_dir: &Path, stage: &Stage) -> bool {
    stage.status == StageStatus::NeedsAdjudication
        && unapplied_dispute_count(work_dir, stage) == 0
        && (stage.session.is_none() || settled_by_verdict(work_dir, stage))
}

/// Whether the daemon can run the completion: the stage is verdict-held
/// (possibly naming its waiting session) and no operator hold is active.
pub(crate) fn is_held_for_completion(work_dir: &Path, stage: &Stage) -> bool {
    is_verdict_held(work_dir, stage) && !stage.held
}

/// Hand a verdict-held stage back to its waiting session, or re-queue it
/// when sessionless, then append `failures` to its feedback. Returns whether
/// the saved stage is queued or running the resumed session. An operator
/// hold with a named session defers hand-back until the sweep retires it. A
/// named session whose record has ended is released and the stage re-queued:
/// the crash path has already dealt with it, so nothing would recover a
/// resume.
///
/// The failures follow the transition, so a failed transition the caller
/// retries never lists them twice. Every caller runs on the daemon's
/// scheduling thread, which also spawns the fresh session, so its signal
/// reads them. The resumed session reads them through its verdict wait.
/// A failed append after the transition is logged: an `Err`
/// would only have the caller retry a hand-back that already happened.
///
/// Takes the stage's dispute lock, so it must never run while the caller
/// holds that lock: two `flock` descriptors in one process conflict.
pub(crate) fn hand_back_held_stage(
    work_dir: &Path,
    stage_id: &str,
    failures: &[String],
) -> Result<bool> {
    let handed = hand_back_held_stage_with(work_dir, stage_id, |_| failures.to_vec())?;
    Ok(handed.is_some())
}

/// [`hand_back_held_stage`] with the failures composed under the dispute lock
/// from whether a session still waits to resume. Returns them when the stage
/// was handed back.
pub(crate) fn hand_back_held_stage_with(
    work_dir: &Path,
    stage_id: &str,
    failures: impl FnOnce(bool) -> Vec<String>,
) -> Result<Option<Vec<String>>> {
    let _claim = lock_stage_dispute_dir_for_daemon(&work_dir.join("disputes").join(stage_id))?;
    let stage = load_stage(stage_id, work_dir)?;
    if !is_verdict_held(work_dir, &stage) || (stage.held && stage.session.is_some()) {
        return Ok(None);
    }
    let ended = stage
        .session
        .clone()
        .filter(|id| session_has_ended(work_dir, id));
    let failures = failures(stage.session.is_some() && ended.is_none());
    let mut resumed = None;
    let saved = update_stage(stage_id, work_dir, |s| {
        if s.status == StageStatus::NeedsAdjudication {
            match s.session.clone() {
                None => s.try_transition(StageStatus::Queued)?,
                Some(session) if !s.held && ended.as_ref() == Some(&session) => {
                    s.release_session();
                    s.try_transition(StageStatus::Queued)?;
                }
                Some(session) if !s.held => {
                    s.resume_from_verdict(&session)?;
                    resumed = Some(session);
                }
                Some(_) => {}
            }
        }
        Ok(())
    })?;
    let resumed = resumed
        .filter(|id| saved.status == StageStatus::Executing && saved.session.as_ref() == Some(id));
    if saved.status != StageStatus::Queued && resumed.is_none() {
        return Ok(None);
    }
    finish_hand_back(work_dir, stage_id, &failures, resumed.as_deref());
    Ok(Some(failures))
}

/// Whether the record of `session_id` is in a terminal state. A missing or
/// unreadable record says nothing about the session.
fn session_has_ended(work_dir: &Path, session_id: &str) -> bool {
    matches!(
        load_session_exact(work_dir, session_id),
        Ok(Some(session)) if session.status.is_terminal()
    )
}

fn finish_hand_back(work_dir: &Path, stage_id: &str, failures: &[String], resumed: Option<&str>) {
    if let Err(error) = feedback::append_completion_failures(work_dir, stage_id, failures) {
        tracing::warn!(target: "loom::adjudication", stage = %stage_id,
            error = %format!("{error:#}"),
            "the stage's feedback lacks the verdict completion's failures");
    }
    let message = if let Some(session_id) = resumed {
        if let Err(error) = refresh_for_resume(
            work_dir,
            stage_id,
            session_id,
            "resumed after a failed verdict completion",
        ) {
            tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                session = %session_id, %error,
                "could not refresh the heartbeat of a session resumed after a failed verdict completion");
        }
        "resumed the waiting session with the verdict completion's failures"
    } else {
        "handed the verdict-held stage to a fresh session"
    };
    tracing::info!(target: "loom::adjudication", stage = %stage_id,
        failures = failures.len(), "{message}");
}
