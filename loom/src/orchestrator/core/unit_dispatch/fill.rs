use std::path::Path;

use anyhow::Result;

use crate::fs::work_dir::load_lane_efforts;
use crate::models::stage::Stage;
use crate::unit_claims;
use crate::units::{decide::fill, queue};

/// DP1: writes the stage's queue from `unit_claims::effective_units` (the units as
/// the claim check amended them, their `owns` mapped to the repository root) when
/// the stage is a standard one with units and no queue file exists. Ok(true) when
/// it wrote one. The caller holds the stage admission lock.
pub(in crate::orchestrator::core) fn fill_queue(work_dir: &Path, stage: &Stage) -> Result<bool> {
    // The tick passes standard stages alone: any other queue would hold the gate for good.
    if !stage.has_unit_queue() || queue::load(work_dir, &stage.id)?.is_some() {
        return Ok(false);
    }
    let units = fill::rooted(
        unit_claims::effective_units(work_dir, stage)?,
        stage.working_dir.as_deref(),
    );
    let efforts = load_lane_efforts(work_dir);
    queue::update(work_dir, &stage.id, |queue| {
        queue.units = fill::fill_entries(&units, &efforts);
        Ok(true)
    })
}

#[cfg(test)]
#[path = "fill_tests.rs"]
mod tests;
