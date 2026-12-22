//! Compare-and-set changes to a live host-job record, and the
//! tick step that settles a `Running` record no runner holds.

use std::path::Path;

use anyhow::Result;
use chrono::Utc;

use super::{bounded_detail, store, test_jobs, JobKind, JobRecord, JobState};

/// What a job that never got a child records.
pub(super) const NEVER_STARTED: &str = "verify-host never started";

/// The outcome of a compare-and-set on a job's record.
pub(super) enum Cas {
    Applied(JobRecord),
    /// The record moved on; this is the job's record as it stands, if any.
    Refused(Option<JobRecord>),
}

/// Fail every live job that is `Running` with no `pid` and is
/// not `held`: the runner writes `Running` only for a job it is about to
/// spawn, holds it from the spawn on, and a previous daemon's `Running`
/// record is interrupted by startup recovery before the first tick. Returns
/// the records it failed; a failure on one stage is logged and skipped.
pub(super) fn fail_unheld_running(
    work_dir: &Path,
    held: &dyn Fn(&str) -> bool,
) -> Result<Vec<JobRecord>> {
    let mut failed = Vec::new();
    for stage_id in store::stage_ids(work_dir)? {
        match store::load_current(work_dir, &stage_id).and_then(|record| {
            record.map_or(Ok(None), |record| fail_if_unheld(work_dir, &record, held))
        }) {
            Ok(record) => failed.extend(record),
            Err(error) => warn_stage(&stage_id, &error),
        }
    }
    match test_jobs::running(work_dir) {
        Ok(records) => {
            for record in records {
                match fail_if_unheld(work_dir, &record, held) {
                    Ok(record) => failed.extend(record),
                    Err(error) => warn_stage(&record.stage_id, &error),
                }
            }
        }
        Err(error) => warn_stage("-", &error),
    }
    Ok(failed)
}

fn fail_if_unheld(
    work_dir: &Path,
    record: &JobRecord,
    held: &dyn Fn(&str) -> bool,
) -> Result<Option<JobRecord>> {
    if record.state != JobState::Running || record.pid.is_some() || held(&record.id) {
        return Ok(None);
    }
    let cas = compare_and_set(
        work_dir,
        &record.stage_id,
        &record.id,
        JobState::Running,
        |r| {
            end_record(r, JobState::Failed, Some(NEVER_STARTED.to_string()));
        },
    )?;
    Ok(match cas {
        Cas::Applied(record) => Some(record),
        Cas::Refused(_) => None,
    })
}

/// Under the stage lock, apply `change` when the live record is this job
/// in state `expected`.
pub(super) fn compare_and_set(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    expected: JobState,
    change: impl FnOnce(&mut JobRecord),
) -> Result<Cas> {
    let _lock = store::lock_stage(work_dir, stage_id)?;
    match store::live_record(work_dir, stage_id, job_id)? {
        Some(mut record) if record.id == job_id && record.state == expected => {
            change(&mut record);
            if record.kind == JobKind::Test {
                test_jobs::save_record(work_dir, &record)?;
            } else {
                store::save_current(work_dir, &record)?;
            }
            Ok(Cas::Applied(record))
        }
        Some(record) if record.id == job_id => Ok(Cas::Refused(Some(record))),
        _ => Ok(Cas::Refused(store::load_job_record(
            work_dir, stage_id, job_id,
        )?)),
    }
}

pub(super) fn end_record(record: &mut JobRecord, state: JobState, detail: Option<String>) {
    record.state = state;
    record.detail = detail.as_deref().map(bounded_detail);
    record.finished_at = Some(Utc::now());
}

fn warn_stage(stage_id: &str, error: &anyhow::Error) {
    tracing::warn!(
        id = %stage_id,
        error = %format!("{error:#}"),
        "could not fail a host job no runner holds"
    );
}
