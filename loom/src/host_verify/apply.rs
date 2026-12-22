//! What the daemon does with a finished host job: complete the stage a
//! passing `Complete` run verified, record the checkpoint of a failed one,
//! count failed completions and repeated check failures,
//! hand a `VerdictComplete` job to `verdict_complete::apply_verdict_completion`,
//! or a `Freeze` job to `freeze::apply_freeze_result`.
//!
//! The orchestrator calls [`apply_finished`] for every record the runner
//! reports and, at startup, for every terminal record the retry owner lists.
//! A binding or ownership failure is an
//! `Ok` outcome; `Err` is an I/O or state-file failure a later attempt may
//! not hit. Every step is safe to repeat after a crash between the stage
//! transition and the `applied` marker. The marker is written last: the
//! session's waiter (`commands/stage/complete_relay.rs`) reads the marker
//! first and only then the stage and the checkpoint, so the transition and
//! the checkpoints must exist before it does.

use std::path::Path;

use anyhow::{Context, Result};

use super::apply_binding::{binding_failed, binding_reason, verify_bound_run, with_gates_held};
use super::apply_rejection::{receipt_recorded, record_acceptance};
use super::{
    bounded_detail, freeze, gates, store, verdict_complete, JobKind, JobRecord, JobResult, JobState,
};
use crate::fs::locking::locked_dir_update;
use crate::fs::session_files::load_session_exact;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::stage_service::ownership::owns_stage_as;

#[path = "churn.rs"]
mod churn;
use churn::{charge_check, record_failed_attempt, reject_passed_run};

/// The job file whose presence marks a job as applied; its content says how.
pub const APPLIED_MARKER: &str = "applied";

/// The session kinds that complete their own stage: a worktree stage session
/// and a knowledge session in the main repository.
pub(super) const COMPLETING_SESSION_TYPES: &[SessionType] =
    &[SessionType::Stage, SessionType::Knowledge];

/// How a finished job was applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// The stage was completed at `commit`.
    Completed { commit: String },
    /// A checkpoint was written: a failed run, or a passing run a binding
    /// refused.
    Recorded,
    /// The contracts were frozen; `files` is the number the freeze recorded.
    FreezeAccepted { files: usize },
    /// The contract run was refused: the refusal is recorded, the stage stays Executing.
    FreezeRefused(String),
    /// No stage transition or checkpoint. The reason includes any check charge.
    Ignored(String),
    /// The stage went back to its waiting session, or to a fresh one when none
    /// waits, for the reason given.
    HandedBack(String),
}

/// Apply the finished job `record`, then mark it applied. A job already
/// marked, or one still running, is left alone.
pub fn apply_finished(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    if !record.state.is_terminal() {
        return Ok(Applied::Ignored("the job has not finished".to_string()));
    }
    if is_applied(work_dir, record)? {
        return Ok(Applied::Ignored("already applied".to_string()));
    }
    let applied = match record.kind {
        JobKind::Check => charge_check(work_dir, record)?,
        JobKind::Freeze => apply_freeze(work_dir, record)?,
        JobKind::Complete => apply_complete(work_dir, record)?,
        JobKind::VerdictComplete => verdict_complete::apply_verdict_completion(work_dir, record)?,
        JobKind::Test => Applied::Ignored("a test job changes no stage".to_string()),
    };
    let note = bounded_detail(&describe(&applied));
    store::save_record_file(work_dir, record, APPLIED_MARKER, note.as_bytes())?;
    Ok(applied)
}

fn is_applied(work_dir: &Path, record: &JobRecord) -> Result<bool> {
    let marker = store::load_job_file(work_dir, &record.stage_id, &record.id, APPLIED_MARKER)?;
    Ok(marker.is_some())
}

/// The marker's content: what the application did, for a waiter to print.
fn describe(applied: &Applied) -> String {
    match applied {
        Applied::Completed { commit } => format!("completed the stage at {commit}"),
        Applied::Recorded => "recorded a checkpoint".to_string(),
        Applied::FreezeAccepted { files } => format!("froze the contracts ({files} files)"),
        Applied::FreezeRefused(message) => freeze::refused_note(message),
        Applied::Ignored(reason) => reason.clone(),
        Applied::HandedBack(reason) => format!("handed the stage back: {reason}"),
    }
}

fn apply_freeze(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    let stage = load_stage(&record.stage_id, work_dir)?;
    let session = load_session_exact(work_dir, &record.session_id)?;
    let owns = session.is_some_and(|session| {
        owns_stage_as(
            &stage,
            &session,
            &record.stage_id,
            &record.session_id,
            &[SessionType::Contract],
        )
    });
    // A writer parked on `AskUserQuestion` still owns the stage, and the freeze
    // takes it back to `Executing`.
    let running = matches!(
        stage.status,
        StageStatus::Executing | StageStatus::WaitingForInput
    );
    if !owns || !running {
        return Ok(Applied::Ignored(freeze::WRITER_GONE.to_string()));
    }
    freeze::apply_freeze_result(work_dir, record)
}

fn apply_complete(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    match record.state {
        JobState::Passed => apply_passed(work_dir, record),
        JobState::Failed => apply_failed(work_dir, record),
        // A cancelled or interrupted run says nothing about the criteria: a
        // checkpoint would replace the `latest` attempt a block reads and
        // spend one of the session's evidence nonces.
        _ => Ok(Applied::Recorded),
    }
}

fn completing_session(
    work_dir: &Path,
    stage: &Stage,
    record: &JobRecord,
) -> Result<Option<Session>> {
    // Ownership is judged on the records read here: a failure to read state
    // is an `Err` a later attempt may not hit, never the verdict that the
    // session lost the stage.
    let session = load_session_exact(work_dir, &record.session_id)?;
    Ok(session.filter(|session| {
        owns_stage_as(
            stage,
            session,
            &record.stage_id,
            &record.session_id,
            COMPLETING_SESSION_TYPES,
        )
    }))
}

fn apply_failed(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    let stage = load_stage(&record.stage_id, work_dir)?;
    // The successor of a handed-off, retired or reset session runs its own
    // completion.
    let Some(session) = completing_session(work_dir, &stage, record)? else {
        return Ok(Applied::Ignored(
            "session no longer owns the stage".to_string(),
        ));
    };
    record_failed_attempt(work_dir, &stage, &session, record)
}

fn apply_passed(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    let result = store::load_result(work_dir, &record.stage_id, &record.id)?
        .with_context(|| format!("host job {} passed without a result", record.id))?;
    let stage = load_stage(&record.stage_id, work_dir)?;
    if stage.status == StageStatus::Completed {
        return resume_completed(work_dir, &stage, record, &result);
    }
    if let Some(reason) = check_outside_lock(work_dir, record)? {
        return reject_passed_run(work_dir, &stage, record, &result, &reason);
    }
    #[cfg(test)]
    super::apply_binding::hooks::run_before_completion_lock();
    match complete_stage(work_dir, record, &result)? {
        Ok(completed) => {
            settle_completed(work_dir, &completed, record, &result)?;
            Ok(Applied::Completed {
                commit: result.head,
            })
        }
        Err(reason) => reject_passed_run(work_dir, &stage, record, &result, &reason),
    }
}

/// A stage a previous application already completed: finish the steps after
/// the transition, or leave a stage completed from other content alone.
fn resume_completed(
    work_dir: &Path,
    stage: &Stage,
    record: &JobRecord,
    result: &JobResult,
) -> Result<Applied> {
    if stage.completed_commit.as_deref() != Some(result.head.as_str()) {
        return Ok(Applied::Ignored(
            "the stage was completed from other content".to_string(),
        ));
    }
    settle_completed(work_dir, stage, record, result)?;
    Ok(Applied::Ignored("already completed".to_string()))
}

/// The checks that only read, so they run outside the lock: the stage and
/// session bindings, and the completion gates that compare against a
/// recorded fingerprint (`gates::refusal`), run again here because the tree
/// or the review can change while the run goes. `Some(reason)` refuses the
/// run; `Err` is a failure to read state.
fn check_outside_lock(work_dir: &Path, record: &JobRecord) -> Result<Option<String>> {
    load_stage(&record.stage_id, work_dir)?;
    load_session_exact(work_dir, &record.session_id)?;
    if let Err(error) = validate_active_identity(work_dir, &record.stage_id, &record.session_id) {
        return binding_reason(error).map(Some);
    }
    Ok(gates::refusal(work_dir, &record.stage_id))
}

/// The stage/session binding completion requires: the stage is `Executing`
/// and the session owns it as a stage or knowledge session. Shared with block
/// and dispute through `session_owns_stage_as`; `Executing` is completion's
/// alone.
fn validate_active_identity(work_dir: &Path, stage_id: &str, session_id: &str) -> Result<()> {
    let stage = load_stage(stage_id, work_dir)?;
    if stage.status != StageStatus::Executing {
        return Err(binding_failed(format!(
            "stage '{stage_id}' is not executing"
        )));
    }
    crate::stage_service::ownership::session_owns_stage_as(
        work_dir,
        stage_id,
        session_id,
        COMPLETING_SESSION_TYPES,
    )
    .map_err(|error| binding_failed(format!("{error:#}")))
}

/// Complete the stage under the sessions-directory lock, which canonical
/// session writers also take, from the identity check through the transition.
/// The completion gates run again under it and the reviews lock
/// (`with_gates_held`), so a review round recorded since `check_outside_lock`
/// is not missed. `Ok(Err(reason))` names the binding that failed; `Err` is
/// a failure to read or write state.
fn complete_stage(
    work_dir: &Path,
    record: &JobRecord,
    result: &JobResult,
) -> Result<std::result::Result<Stage, String>> {
    let sessions_dir = work_dir.join("sessions");
    let completed = locked_dir_update(&sessions_dir, || {
        validate_active_identity(work_dir, &record.stage_id, &record.session_id)?;
        with_gates_held(work_dir, &record.stage_id, || {
            update_stage(&record.stage_id, work_dir, |stage| {
                bind_and_complete(stage, work_dir, record, result)
            })
        })
    });
    match completed {
        Ok(stage) => Ok(Ok(stage)),
        Err(error) => binding_reason(error).map(Err),
    }
}

/// Require that the stage is still the one the run verified, then complete
/// it at the run's head.
fn bind_and_complete(
    stage: &mut Stage,
    work_dir: &Path,
    record: &JobRecord,
    result: &JobResult,
) -> Result<()> {
    if stage.status != StageStatus::Executing {
        return Err(binding_failed("stage is no longer executing"));
    }
    if stage.session.as_deref() != Some(record.session_id.as_str()) {
        return Err(binding_failed(
            "stage session changed before completion was applied",
        ));
    }
    verify_bound_run(stage, work_dir, record, result)?;
    if stage.stage_type == StageType::Knowledge {
        stage.merged = true;
    }
    stage.completed_commit = Some(result.head.clone());
    stage.try_complete(None)
}

/// The steps after the transition, each skipped once done: retiring the
/// session (the monitor then kills it and merges the stage), then the attempt
/// and receipt in the session's checkpoint. A session without a record has
/// neither to update.
fn settle_completed(
    work_dir: &Path,
    stage: &Stage,
    record: &JobRecord,
    result: &JobResult,
) -> Result<()> {
    let Some(session) = load_session_exact(work_dir, &record.session_id)? else {
        tracing::warn!(
            stage_id = %record.stage_id,
            session_id = %record.session_id,
            "the completed stage's session has no record to update",
        );
        return Ok(());
    };
    // Retiring is best effort and cannot fail the step, so it goes first: a
    // checkpoint write that fails then still leaves the session retired, and
    // the retry (`resume_completed`) finishes only the receipt.
    retire_session(work_dir, &session);
    if !receipt_recorded(work_dir, record)? {
        record_acceptance(work_dir, stage, &session, record, result)?;
    }
    Ok(())
}

/// The daemon's half of `commands::stage::session::cleanup_session_resources`:
/// a sandboxed session cannot write its own record or signal file. Best
/// effort, as in the CLI: the stage is already complete. A record that is
/// already terminal was retired by an earlier attempt.
fn retire_session(work_dir: &Path, session: &Session) {
    if session.status.is_terminal() {
        return;
    }
    let completed = SessionStatus::Completed;
    if let Err(error) = crate::fs::session_files::mark_session_terminal_reason(
        work_dir,
        &session.id,
        completed,
        crate::models::session::SessionExitReason::Completed,
    ) {
        tracing::warn!(session_id = %session.id, error = %format!("{error:#}"), "failed to mark the completed session's record Completed");
    }
    if let Err(error) = crate::orchestrator::signals::remove_signal(&session.id, work_dir) {
        tracing::warn!(session_id = %session.id, error = %format!("{error:#}"), "failed to remove the completed session's signal file");
    }
}

#[cfg(test)]
#[path = "apply_waiting_tests.rs"]
mod waiting_tests;
