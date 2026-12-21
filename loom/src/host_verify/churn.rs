//! Persist failed-run charges before the daemon writes the applied marker.

use std::path::Path;

use anyhow::Result;

use super::{binding_failed, binding_reason, completing_session, Applied};
use crate::fs::stage_store::{load_stage, update_stage};
use crate::host_verify::run_fingerprint::failing_fingerprint;
use crate::host_verify::submit::quiet::requested_only_by_autorun;
use crate::host_verify::{
    apply_rejection, excerpt, store, CriterionOutcome, JobRecord, JobResult, JobState,
};
use crate::models::dispute::strip_control;
use crate::models::session::Session;
use crate::models::stage::{RunKind, Stage, StageStatus, MAX_FAILED_RUNS};
use crate::stage_service::ownership::matches_attempt;

/// Why an unjoined daemon check is not charged to the stage's failed-run budget.
///
/// The daemon starts a gate job at every quiet point; a failure no session
/// asked for or read must not park the stage. Returning before
/// `record_failed_run` leaves `record.submission_order` out of
/// `applied_orders`, so when a session later reads that failure the answer
/// carries the same order with a new job id, is not a replay, and is charged
/// once as that session's check; any further answer is a replay. A daemon
/// check a session joined (its `requests` hold a session request id) is
/// charged as at the stage base.
const UNJOINED_AUTORUN: &str = "a check the daemon started and no session joined is not counted";

/// The statuses in which an owning session's completion run is applied: a
/// session whose run is still going can ask the user or file a dispute.
const COMPLETION_STATUSES: &[StageStatus] = &[
    StageStatus::Executing,
    StageStatus::WaitingForInput,
    StageStatus::NeedsAdjudication,
];

/// Change the stage under its lock only while `record`'s session still owns
/// it in one of `statuses`: a park, reset or handoff since the caller's reads
/// must not touch the successor's counters. `Ok(Some(reason))` says nothing
/// changed.
fn update_owned_stage(
    work_dir: &Path,
    record: &JobRecord,
    statuses: &[StageStatus],
    change: impl FnOnce(&mut Stage),
) -> Result<Option<String>> {
    let updated = update_stage(&record.stage_id, work_dir, |stage| {
        if !statuses.contains(&stage.status) || !matches_attempt(stage, &record.session_id) {
            return Err(binding_failed("stage or session changed during the run"));
        }
        change(stage);
        Ok(())
    });
    match updated {
        Ok(_) => Ok(None),
        Err(error) => binding_reason(error).map(Some),
    }
}

pub(crate) fn charge_failed_run(
    work_dir: &Path,
    record: &JobRecord,
    outcomes: &[CriterionOutcome],
    error: Option<&str>,
) -> Result<()> {
    let fp = failing_fingerprint(outcomes, error).unwrap_or_else(|| "no-failing-criterion".into());
    let skipped = update_owned_stage(work_dir, record, COMPLETION_STATUSES, |stage| {
        stage.retry.record_failed_run(
            &record.id,
            record.submission_order,
            RunKind::Completion,
            &fp,
        );
    })?;
    if let Some(reason) = skipped {
        tracing::info!(stage = %record.stage_id, job = %record.id, reason,
            "failed completion not counted");
    }
    Ok(())
}

pub(crate) fn charge_check(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    if record.state != JobState::Failed {
        return Ok(Applied::Ignored("the check did not fail".into()));
    }
    if record.contracts {
        return Ok(Applied::Ignored("contract checks do not count".into()));
    }
    if record.at_base {
        return Ok(Applied::Ignored("checks at base do not count".into()));
    }
    if requested_only_by_autorun(record) {
        return Ok(Applied::Ignored(UNJOINED_AUTORUN.into()));
    }
    let stage = load_stage(&record.stage_id, work_dir)?;
    if stage.status != StageStatus::Executing {
        return Ok(Applied::Ignored("stage is not executing".into()));
    }
    if completing_session(work_dir, &stage, record)?.is_none() {
        return Ok(Applied::Ignored("session no longer owns the stage".into()));
    }
    let (outcomes, error) = failure_inputs(work_dir, record)?;
    let Some(fp) = failing_fingerprint(&outcomes, error.as_deref()) else {
        return Ok(Applied::Ignored("no failing criterion or job error".into()));
    };
    let mut count = None;
    let mut replayed = false;
    let skipped = update_owned_stage(work_dir, record, &[StageStatus::Executing], |stage| {
        let order = record.submission_order;
        replayed = stage.retry.is_replay(&record.id, order);
        count = stage
            .retry
            .record_failed_run(&record.id, order, RunKind::Check, &fp);
    })?;
    Ok(Applied::Ignored(
        skipped.unwrap_or_else(|| check_marker(replayed, count)),
    ))
}

/// What applying a failed check did, for the applied marker. A replayed job's
/// `count` is the stage's counter whether or not the job was ever charged.
fn check_marker(replayed: bool, count: Option<u32>) -> String {
    match count {
        Some(n) if replayed => format!(
            "failed check already recorded: {n} of {MAX_FAILED_RUNS} failed runs counted, \
             this replay adds none"
        ),
        Some(n) => format!("failed check counted: {n} of {MAX_FAILED_RUNS}"),
        None if replayed => "failed check already recorded: no failed runs counted".into(),
        None => {
            "failed check not counted: its failure differs from the previous failed run's".into()
        }
    }
}

/// A session that lost the stage, or a parked stage, keeps its counters.
pub(crate) fn clear_failed_runs(work_dir: &Path, record: &JobRecord) -> Result<()> {
    update_owned_stage(work_dir, record, COMPLETION_STATUSES, |stage| {
        stage
            .retry
            .clear_failed_runs(&record.id, record.submission_order);
    })?;
    Ok(())
}

fn failure_inputs(
    work_dir: &Path,
    record: &JobRecord,
) -> Result<(Vec<CriterionOutcome>, Option<String>)> {
    if let Some(result) = store::load_result(work_dir, &record.stage_id, &record.id)? {
        return Ok((result.criteria, result.error));
    }
    let progress = store::read_progress(work_dir, &record.stage_id, &record.id)?;
    Ok((progress, None))
}

pub(super) fn record_failed_attempt(
    work_dir: &Path,
    stage: &Stage,
    session: &Session,
    record: &JobRecord,
) -> Result<Applied> {
    // A retry after the checkpoint reuses its evidence nonce and the charge's job id.
    let applied = apply_rejection::record_failure(work_dir, stage, session, record)?;
    let (outcomes, error) = failure_inputs(work_dir, record)?;
    charge_failed_run(work_dir, record, &outcomes, error.as_deref())?;
    Ok(applied)
}

#[cfg(test)]
#[path = "churn_tests.rs"]
mod tests;

pub(super) fn reject_passed_run(
    work_dir: &Path,
    stage: &Stage,
    record: &JobRecord,
    result: &JobResult,
    reason: &str,
) -> Result<Applied> {
    let reason = strip_control(reason, &['\n', '\t']);
    store::save_job_file(
        work_dir,
        &record.stage_id,
        &record.id,
        excerpt::REJECTION_FILE,
        reason.as_bytes(),
    )?;
    let applied = apply_rejection::record_rejection(work_dir, stage, record, result, &reason)?;
    clear_failed_runs(work_dir, record)?;
    Ok(applied)
}
