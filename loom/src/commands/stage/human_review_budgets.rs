//! The parking budgets `loom stage human-review --approve` releases.
//!
//! Approve changes no filed counter and no audit row: dispute and amendment
//! budgets read filed minus the baseline recorded here, so each binds again
//! for its full allowance after the approval.

use anyhow::Result;
use std::path::Path;

use super::super::skip_retry::reset_contract_budget;
use crate::models::stage::dispute_budgets::record_approval;
use crate::models::stage::Stage;
use crate::plan::amendment::verdicts_charged;

/// Counts read before the stage lock is taken, for `release_budgets`.
pub(super) struct ApprovalCounts {
    /// Accepted verdicts that amended the plan, charged to this stage.
    pub(super) amendments: u32,
}

/// Read the counts approve rebases its baselines on. Runs outside the stage
/// lock: verdict apply takes the plan-versions lock before the stage lock, so
/// reading it inside the `update_stage` closure would invert that order.
pub(super) fn counts_before_approval(stage_id: &str, work_dir: &Path) -> Result<ApprovalCounts> {
    let amendments = verdicts_charged(work_dir, stage_id)?;
    Ok(ApprovalCounts { amendments })
}

/// Release every budget that can park a stage for human review. Called only
/// inside the locked `update_stage` closure, after `try_approve_review`
/// succeeded, so a refused transition releases nothing.
///
/// | Counter | Release |
/// | --- | --- |
/// | `fix_attempts` | zeroed |
/// | `stall_recoveries` | zeroed |
/// | `merge.handbacks` | zeroed (approve and `apply_reset` are its only levers) |
/// | contract respawns | `reset_contract_budget`; a frozen stage keeps its count |
/// | dispute budgets, every kind | baseline moved by `record_approval` |
/// | failed runs | zeroed with fingerprint and job id; the applied submission order stays, so an earlier job is a replay |
/// | review rounds | rebased through `review_release_at`; earlier harvested rounds stop counting |
/// | stage-wide disputes | rebased by `record_approval` |
/// | amendment cap | baseline moved by `record_approval` to `counts.amendments` |
/// | `evidence_rounds` | none needed: every filing zeroes it (`stage_service/dispute.rs`, `dispute_kinds.rs`); its cap is read only on a `NeedsAdjudication` stage |
/// | adjudication and apply attempts | none needed: kept per dispute id, and approve closes open disputes |
/// | evidence nonces | none needed: kept per `(stage_id, session_id)` checkpoint, and approve queues a fresh session |
/// | merge-resolver attempts | none needed: cleared by the routing that parks the stage (`merge_handler/review_route.rs`, `resolver_give_up.rs`) |
/// | `retry_count` | none needed: it parks at `Blocked`; its lever is `loom stage retry` |
pub(super) fn release_budgets(
    stage: &mut Stage,
    work_dir: &Path,
    counts: &ApprovalCounts,
) -> Result<()> {
    stage.fix_attempts = 0;
    stage.stall_recoveries = 0;
    stage.merge.handbacks = 0;
    reset_contract_budget(stage, work_dir)?;
    record_approval(stage, counts.amendments);
    stage.release_retry_bounds(chrono::Utc::now());
    Ok(())
}
