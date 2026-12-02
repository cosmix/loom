use super::tick_state::keeps_memory;
use crate::models::stage::StageStatus::*;

#[test]
fn memory_is_kept_for_completed_and_pending_stages() {
    for status in [Completed, Queued, WaitingForDeps] {
        assert!(keeps_memory(&status), "{status:?}");
    }
    for status in [
        Executing,
        WaitingForInput,
        Blocked,
        NeedsHandoff,
        Skipped,
        MergeConflict,
        CompletedWithFailures,
        MergeBlocked,
        NeedsHumanReview,
        NeedsAdjudication,
    ] {
        assert!(!keeps_memory(&status), "{status:?}");
    }
}
