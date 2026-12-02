//! Per-stage memory of what the scheduler has already done or logged, so a
//! condition that lasts many ticks is acted on or reported once.

use std::collections::{HashMap, HashSet};

use crate::models::stage::StageStatus;

/// Stages whose merge was retried, and the skip reasons logged for each stage.
#[derive(Default)]
pub(super) struct TickStates {
    merge_retries: HashSet<String>,
    skip_reasons: HashMap<String, Vec<SkipReason>>,
}

/// Why the scheduler passed over a stage; each is logged once per stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SkipReason {
    /// The dependency check refused the spawn.
    DependencyRefusal,
    /// Base-branch resolution reported the stage as not schedulable yet.
    SchedulingError,
    /// The graph holds the stage ready but its file's dependencies are unmet.
    QueuedWriteback,
    /// The target guard record cannot be read.
    TargetGuardRecord,
}

impl TickStates {
    /// Record a merge retry; true the first time since the stage was forgotten.
    pub(super) fn first_merge_retry(&mut self, stage_id: &str) -> bool {
        self.merge_retries.insert(stage_id.to_owned())
    }

    /// Record `reason`; true when it has not been logged for the stage yet.
    pub(super) fn first_skip_log(&mut self, stage_id: &str, reason: SkipReason) -> bool {
        let reasons = self.skip_reasons.entry(stage_id.to_owned()).or_default();
        if reasons.contains(&reason) {
            return false;
        }
        reasons.push(reason);
        true
    }

    /// Drop both kinds of memory for the stage, so each can happen again.
    pub(super) fn forget_stage(&mut self, stage_id: &str) {
        self.merge_retries.remove(stage_id);
        self.skip_reasons.remove(stage_id);
    }
}

/// Whether a stage in `status` keeps its memory; a sync forgets all others.
pub(super) fn keeps_memory(status: &StageStatus) -> bool {
    matches!(
        status,
        StageStatus::Completed | StageStatus::Queued | StageStatus::WaitingForDeps
    )
}
