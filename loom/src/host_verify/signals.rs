//! Retirement and restart recovery for host verification jobs.
//!
//! Criterion groups have persistent guardians. Loom writes to each private
//! control FIFO; the guardian signals its own group. Stored PGIDs are never
//! sent a signal, because they may have been recycled after a leader exited.

use std::path::Path;

use anyhow::Result;
use chrono::Utc;

use super::runner_records::{compare_and_set, end_record, Cas};
use super::{store, test_jobs, JobRecord, JobState};
use crate::process::OwnedProcess;

const RESTART_DETAIL: &str = "daemon restarted during the run";

pub(super) fn retire(work_dir: &Path, stage_id: &str, job_id: &str, process: &mut OwnedProcess) {
    process.retire();
    kill_groups(work_dir, stage_id, job_id);
}

/// Stop a job's criteria, then undo a trial overlay its stopped child left
/// behind. Every caller runs once the child is gone or being killed.
pub(super) fn kill_groups(work_dir: &Path, stage_id: &str, job_id: &str) {
    signal_groups(work_dir, stage_id, job_id);
    super::child_contracts::undo_stopped_overlay(work_dir, stage_id, job_id);
}

/// Ask every recorded guardian to stop its own group. Group lines without a
/// guardian anchor are never signalled.
fn signal_groups(work_dir: &Path, stage_id: &str, job_id: &str) {
    let groups = match store::load_group_anchors(work_dir, stage_id, job_id) {
        Ok(groups) => groups,
        Err(error) => {
            tracing::warn!(stage = %stage_id, job = %job_id,
                error = %format!("{error:#}"), "could not read criterion group controls");
            return;
        }
    };
    for group in groups {
        if let Err(error) = group.signal() {
            tracing::warn!(stage = %stage_id, job = %job_id,
                error = %format!("{error:#}"), "criterion group may survive retirement");
        }
    }
}

enum Found {
    Interrupted(JobRecord),
    Retry(JobRecord),
    Cancelled(JobRecord),
}

/// Interrupt running jobs. Their watchdogs stop the host-child groups, and
/// their criterion guardians stop the separately grouped commands.
/// Cancelled jobs are retried too: a private FIFO has no reader after prior
/// retirement, so repeating it cannot reach an unrelated process group.
pub fn recover_after_restart(work_dir: &Path) -> Result<Vec<JobRecord>> {
    let (mut interrupted, mut retry, mut cancelled) = (Vec::new(), Vec::new(), Vec::new());
    for stage_id in store::stage_ids(work_dir)? {
        match interrupt(work_dir, &stage_id) {
            Ok(Some(Found::Interrupted(record))) => interrupted.push(record),
            Ok(Some(Found::Retry(record))) => retry.push(record),
            Ok(Some(Found::Cancelled(record))) => cancelled.push(record),
            Ok(None) => {}
            Err(error) => tracing::warn!(stage = %stage_id,
                error = %format!("{error:#}"), "could not interrupt host job"),
        }
        let current = store::load_current(work_dir, &stage_id)
            .ok()
            .flatten()
            .map(|record| record.id);
        if let Err(error) = retire_historical_groups(work_dir, &stage_id, current.as_deref()) {
            tracing::warn!(stage = %stage_id, error = %format!("{error:#}"),
                "could not inspect superseded host job groups");
        }
    }
    match test_jobs::running(work_dir) {
        Ok(records) => {
            for record in records {
                let result = compare_and_set(
                    work_dir,
                    &record.stage_id,
                    &record.id,
                    JobState::Running,
                    |r| end_record(r, JobState::Interrupted, Some(RESTART_DETAIL.to_string())),
                );
                match result {
                    Ok(Cas::Applied(record)) => interrupted.push(record),
                    Ok(Cas::Refused(_)) => {}
                    Err(error) => tracing::warn!(stage = %record.stage_id, job = %record.id,
                        error = %format!("{error:#}"), "could not interrupt test job"),
                }
            }
        }
        Err(error) => {
            tracing::warn!(error = %format!("{error:#}"), "could not list running test jobs")
        }
    }
    let stopping: Vec<&JobRecord> = interrupted.iter().chain(&retry).chain(&cancelled).collect();
    for record in stopping {
        kill_groups(work_dir, &record.stage_id, &record.id);
    }
    Ok(interrupted)
}

fn retire_historical_groups(work_dir: &Path, stage_id: &str, current: Option<&str>) -> Result<()> {
    for job_id in store::job_ids(work_dir, stage_id)? {
        if Some(job_id.as_str()) == current {
            continue;
        }
        match store::load_groups(work_dir, stage_id, &job_id) {
            Ok(groups) if !groups.is_empty() => {
                kill_groups(work_dir, stage_id, &job_id);
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(stage = %stage_id, job = %job_id,
                error = %format!("{error:#}"), "could not inspect old group controls"),
        }
    }
    Ok(())
}

fn interrupt(work_dir: &Path, stage_id: &str) -> Result<Option<Found>> {
    let _lock = store::lock_stage(work_dir, stage_id)?;
    let Some(mut record) = store::load_current(work_dir, stage_id)? else {
        return Ok(None);
    };
    if store::cancelled_after_start(&record) {
        return Ok(Some(Found::Cancelled(record)));
    }
    if matches!(
        record.state,
        JobState::Interrupted | JobState::Passed | JobState::Failed
    ) {
        return Ok(Some(Found::Retry(record)));
    }
    if record.state != JobState::Running {
        return Ok(None);
    }
    record.state = JobState::Interrupted;
    record.detail = Some(RESTART_DETAIL.to_string());
    record.finished_at = Some(Utc::now());
    store::save_current(work_dir, &record)?;
    Ok(Some(Found::Interrupted(record)))
}
