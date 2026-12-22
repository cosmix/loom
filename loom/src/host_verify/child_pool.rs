//! Check-slot pool setup for a host job process.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use super::super::slot_wait::{save_slot_wait, SlotWait};
use super::super::{test_jobs, JobKind, JobRecord};
use crate::fs::stage_store::load_stage;
use crate::user_config::ceilings::check_commands_in_force;
use crate::verify::criteria::slots::{
    enter_job_pool, JobPool, JobPoolGuard, Pool, SlotMode, WaitState,
};

/// Enter the project's check-slot pool for the duration of `record`'s job.
pub(super) fn enter_pool(work_dir: &Path, record: &JobRecord) -> Result<JobPoolGuard> {
    let ceiling_root = work_dir.to_path_buf();
    let pool = Pool::new(
        work_dir,
        Arc::new(move || check_commands_in_force(&ceiling_root)),
    )?;
    let mode = slot_mode(work_dir, record);
    let wait_root = work_dir.to_path_buf();
    let kind = record.kind;
    let stage_id = record.stage_id.clone();
    let job_id = record.id.clone();
    let on_wait = Arc::new(move |state: WaitState| {
        let wait = SlotWait::from(&state);
        if let Err(error) = save_slot_wait(&wait_root, kind, &stage_id, &job_id, &wait) {
            tracing::warn!(
                stage = %stage_id,
                job = %job_id,
                error = %format!("{error:#}"),
                "cannot save check-slot wait"
            );
        }
    });
    Ok(enter_job_pool(JobPool {
        pool,
        mode,
        on_wait,
    }))
}

/// How many check slots each command of `record` takes: every slot in an
/// integration-verify stage or an exclusive test job, one slot otherwise.
pub(in super::super) fn slot_mode(work_dir: &Path, record: &JobRecord) -> SlotMode {
    if let Ok(stage) = load_stage(&record.stage_id, work_dir) {
        if SlotMode::for_stage(stage.stage_type) == SlotMode::All {
            return SlotMode::All;
        }
    }
    if record.kind == JobKind::Test {
        if let Ok(Some(request)) = test_jobs::load_request(work_dir, &record.stage_id, &record.id) {
            if request.exclusive {
                return SlotMode::All;
            }
        }
    }
    SlotMode::One
}
