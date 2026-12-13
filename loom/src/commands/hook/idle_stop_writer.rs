use std::path::Path;

use super::MAX_IDLE_STOP_BLOCKS;
use crate::verify::contracts::{refusal::local_refusal, store::load_freeze};

pub(crate) struct WriterStopFacts {
    pub frozen: bool,
    pub refused: bool,
    pub children_quiet: Option<bool>,
    pub host_job_live: bool,
    pub worked_since_last_block: bool,
    pub blocks_so_far: u32,
    pub background_tasks: u32,
}

pub(crate) fn decide_writer(stage_id: &str, facts: &WriterStopFacts) -> Option<String> {
    if facts.frozen
        || facts.children_quiet != Some(true)
        || facts.host_job_live
        || !facts.worked_since_last_block
        || facts.blocks_so_far >= MAX_IDLE_STOP_BLOCKS
        || facts.background_tasks > 0
    {
        return None;
    }

    let guidance = if facts.refused {
        format!(
            "Stage {stage_id} is in its contract phase and the latest `loom stage contracts freeze {stage_id}` \
             was refused. Fix what it named and run it again with the same flags."
        )
    } else {
        format!(
            "Stage {stage_id} is in its contract phase, no freeze is recorded, and this session runs unattended: \
             nobody reads a final message. Finish with `loom stage contracts freeze {stage_id}`; \
             it waits for its host job, and once it prints `froze the contracts` you stop."
        )
    };
    Some(format!(
        "{guidance} Do not commit and do not complete the stage. Something only a person can give: \
         `loom stage block {stage_id} \"<what is needed and why>\"`."
    ))
}

/// Unreadable records also let the writer stop.
pub(super) fn frozen(work_dir: &Path, stage_id: &str) -> bool {
    !matches!(load_freeze(work_dir, stage_id), Ok(None))
}

pub(super) fn refused(scratch: &Path, session_id: &str) -> bool {
    scratch
        .parent()
        .is_some_and(|root| matches!(local_refusal(root, session_id), Ok(Some(_))))
}
