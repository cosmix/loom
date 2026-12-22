use std::path::Path;

use crate::models::stage::Stage;
use crate::plan::schema::is_sole_standard_stage;

use super::list_all_stages;

/// True when `stage` is Standard and the stage records in `work_dir` hold exactly one
/// Standard and no IntegrationVerify stage. An unreadable store gives false: the
/// stage then behaves as a plain standard stage.
pub fn is_sole_standard(work_dir: &Path, stage: &Stage) -> bool {
    match list_all_stages(work_dir) {
        Ok(all) => {
            is_sole_standard_stage(stage.stage_type, all.iter().map(|record| record.stage_type))
        }
        Err(_) => false,
    }
}
