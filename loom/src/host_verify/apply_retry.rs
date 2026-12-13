//! Durable application retries for terminal host jobs. The job directory owns
//! its attempt count and applied marker, so replacing `current.json` or
//! restarting the daemon cannot lose pending work or reset its retry cap.

use std::path::Path;

use anyhow::{ensure, Context, Result};

use super::apply::{apply_finished, APPLIED_MARKER};
use super::freeze_refuse::NEWER_REFUSAL;
use super::{bounded_detail, freeze, store, verdict_complete, JobKind, JobRecord};
use crate::fs::session_files::load_session_exact;
use crate::fs::stage_store::load_stage;
use crate::models::dispute::strip_control;
use crate::models::session::SessionType;
use crate::models::stage::StageStatus;
use crate::stage_service::ownership::owns_stage_as;
use crate::verify::contracts::refusal::{
    problem_lines, record_job_refusal, run_output_line, JobRefusalOrigin, INFRASTRUCTURE_PREFIX,
};
use crate::verify::contracts::store::load_freeze;

const MAX_APPLY_ATTEMPTS: u32 = 10;
const ATTEMPTS_FILE: &str = "apply-attempts";
const MAX_GIVE_UP_ATTEMPTS: u32 = 5;
const GIVE_UP_ATTEMPTS_FILE: &str = "give-up-attempts";

/// Every retained terminal job without an `applied` marker. Job copies
/// survive both a later submission and a daemon restart.
pub(crate) fn unapplied_terminal_records(work_dir: &Path) -> Result<Vec<JobRecord>> {
    let mut unapplied = Vec::new();
    for stage_id in store::stage_ids(work_dir)? {
        match unapplied_of(work_dir, &stage_id) {
            Ok(records) => unapplied.extend(records),
            Err(error) => tracing::warn!(stage_id = %stage_id,
                error = %format!("{error:#}"), "could not list unapplied host jobs for stage"),
        }
    }
    // Latest jobs publish first; the job-bound refusal writer then refuses
    // any older result for the same contract writer.
    unapplied.sort_by(|left, right| {
        left.stage_id
            .cmp(&right.stage_id)
            .then_with(|| right.submission_order.cmp(&left.submission_order))
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(unapplied)
}

fn unapplied_of(work_dir: &Path, stage_id: &str) -> Result<Vec<JobRecord>> {
    let mut records = Vec::new();
    for job_id in store::job_ids(work_dir, stage_id)? {
        let found = (|| -> Result<Option<JobRecord>> {
            let Some(record) = store::load_job_record(work_dir, stage_id, &job_id)? else {
                anyhow::bail!("job record is missing");
            };
            ensure!(
                record.id == job_id && record.stage_id == stage_id,
                "job record identity does not match its directory"
            );
            if !record.state.is_terminal()
                || store::load_job_file(work_dir, stage_id, &job_id, APPLIED_MARKER)?.is_some()
            {
                return Ok(None);
            }
            Ok(Some(record))
        })();
        match found {
            Ok(Some(record)) => records.push(record),
            Ok(None) => {}
            Err(error) => tracing::warn!(stage_id = %stage_id, job = %job_id,
                error = %format!("{error:#}"), "could not inspect host job for application"),
        }
    }
    Ok(records)
}

pub(crate) fn apply_pending(work_dir: &Path) {
    match unapplied_terminal_records(work_dir) {
        Ok(records) => {
            for record in records {
                apply_record(work_dir, &record);
            }
        }
        Err(error) => tracing::warn!(error = %format!("{error:#}"),
            "could not list unapplied host jobs"),
    }
}

pub(crate) fn apply_record(work_dir: &Path, record: &JobRecord) {
    if let Err(error) = try_apply(work_dir, record) {
        tracing::warn!(stage = %record.stage_id, job = %record.id,
            error = %format!("{error:#}"), "host job application remains pending");
    }
}

fn try_apply(work_dir: &Path, record: &JobRecord) -> Result<()> {
    if store::load_job_file(work_dir, &record.stage_id, &record.id, APPLIED_MARKER)?.is_some() {
        return Ok(());
    }
    let attempts = load_attempts(work_dir, record, ATTEMPTS_FILE, MAX_APPLY_ATTEMPTS)?;
    if attempts == MAX_APPLY_ATTEMPTS {
        return give_up(work_dir, record, "application retries were exhausted");
    }
    let next = attempts + 1;
    save_attempts(work_dir, record, ATTEMPTS_FILE, next)?;
    match apply_finished(work_dir, record) {
        Ok(applied) => tracing::info!(stage = %record.stage_id, job = %record.id,
            applied = ?applied, "host job applied"),
        Err(error) if next < MAX_APPLY_ATTEMPTS => tracing::warn!(
            stage = %record.stage_id, job = %record.id, attempt = next,
            error = %format!("{error:#}"), "host job could not be applied; retrying on the next tick"),
        Err(error) => give_up(work_dir, record, &format!("{error:#}"))?,
    }
    Ok(())
}

fn load_attempts(work_dir: &Path, record: &JobRecord, file: &str, cap: u32) -> Result<u32> {
    let Some(bytes) = store::load_job_file(work_dir, &record.stage_id, &record.id, file)? else {
        return Ok(0);
    };
    let invalid = || format!("invalid attempt count in {file}");
    let text = std::str::from_utf8(&bytes).with_context(invalid)?;
    let attempts: u32 = text.parse().with_context(invalid)?;
    ensure!(attempts <= cap, "attempt count in {file} exceeds cap");
    Ok(attempts)
}

fn save_attempts(work_dir: &Path, record: &JobRecord, file: &str, count: u32) -> Result<()> {
    store::save_job_file(
        work_dir,
        &record.stage_id,
        &record.id,
        file,
        count.to_string().as_bytes(),
    )
}

/// VerdictComplete retries every tick because `verdict_complete::give_up`
/// alone calls `hand_back_held_stage` for this job. Dropping the job would
/// leave the stage held. Revisit if the hand-back gets an owner of its own.
fn give_up(work_dir: &Path, record: &JobRecord, reason: &str) -> Result<()> {
    tracing::error!(stage = %record.stage_id, job = %record.id, reason,
        "host job could not be applied after {MAX_APPLY_ATTEMPTS} attempts");
    if record.kind == JobKind::VerdictComplete {
        verdict_complete::give_up(work_dir, record, reason)?;
    }
    let note = if record.kind == JobKind::Freeze {
        freeze_give_up_note(work_dir, record, reason)?
    } else {
        format!("apply failed: {}", run_output_line(reason))
    };
    store::save_job_file(
        work_dir,
        &record.stage_id,
        &record.id,
        APPLIED_MARKER,
        bounded_detail(&note).as_bytes(),
    )
}

/// A superseded job leaves the newer refusal in charge.
/// For `NotOwner`, the `ContractSessionEnded` handler in
/// `orchestrator/core/event_handler/contract_phase.rs` charges a fresh writer
/// with `charge_contract_respawn` or parks the stage with `request_contract_review`
/// at `MAX_CONTRACT_RESPAWNS`.
/// For `NotRunning`, the new status governs, set by the operator through
/// `loom stage human-review` or by the daemon's requeue.
/// For `AlreadyFrozen`, `load_freeze` in `orchestrator/core/stage_spawn.rs`
/// selects the implementer from the freeze on record.
pub(super) enum FreezeGiveUp {
    Filed(String),
    Superseded,
    NotOwner,
    NotRunning,
    AlreadyFrozen,
}

fn freeze_give_up_note(work_dir: &Path, record: &JobRecord, reason: &str) -> Result<String> {
    let attempts = load_attempts(
        work_dir,
        record,
        GIVE_UP_ATTEMPTS_FILE,
        MAX_GIVE_UP_ATTEMPTS,
    )?;
    let failed = |error: &str| {
        format!(
            "apply failed: {}; the refusal could not be recorded: {error}",
            run_output_line(reason)
        )
    };
    // The fifth failure may be durable even if saving its marker failed.
    if attempts == MAX_GIVE_UP_ATTEMPTS {
        return Ok(failed("refusal retries were exhausted"));
    }
    match record_freeze_failure(work_dir, record, reason) {
        Ok(FreezeGiveUp::Filed(detail)) => Ok(freeze::refused_note(&detail)),
        Ok(FreezeGiveUp::Superseded) => Ok(NEWER_REFUSAL.to_string()),
        Ok(FreezeGiveUp::NotOwner) => Ok(freeze::WRITER_GONE.to_string()),
        Ok(FreezeGiveUp::NotRunning) => Ok("the stage is no longer executing".to_string()),
        Ok(FreezeGiveUp::AlreadyFrozen) => Ok(freeze::ALREADY_FROZEN.to_string()),
        Err(error) => {
            let next = attempts + 1;
            save_attempts(work_dir, record, GIVE_UP_ATTEMPTS_FILE, next)?;
            if next < MAX_GIVE_UP_ATTEMPTS {
                return Err(error);
            }
            let message = error.to_string();
            let line = message.lines().next().unwrap_or_default();
            Ok(failed(&strip_control(line, &[])))
        }
    }
}

pub(super) fn record_freeze_failure(
    work_dir: &Path,
    record: &JobRecord,
    reason: &str,
) -> Result<FreezeGiveUp> {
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
    let running = matches!(
        stage.status,
        StageStatus::Executing | StageStatus::WaitingForInput
    );
    if !owns {
        return Ok(FreezeGiveUp::NotOwner);
    }
    if !running {
        return Ok(FreezeGiveUp::NotRunning);
    }
    if load_freeze(work_dir, &record.stage_id)?.is_some() {
        return Ok(FreezeGiveUp::AlreadyFrozen);
    }
    let detail = format!(
        "{INFRASTRUCTURE_PREFIX}the contract run could not be applied: {}",
        run_output_line(reason)
    );
    let filed = record_job_refusal(
        work_dir,
        &record.stage_id,
        &record.session_id,
        JobRefusalOrigin {
            job_id: record.id.clone(),
            submission_order: record.submission_order,
        },
        &problem_lines(&detail),
    )?;
    if filed {
        Ok(FreezeGiveUp::Filed(detail))
    } else {
        Ok(FreezeGiveUp::Superseded)
    }
}
