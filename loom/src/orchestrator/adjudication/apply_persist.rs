//! The verdict's one locked stage write: the status the verdict chose, its
//! verdict-owned fields and the receipt, then sibling closure and the marker.

use anyhow::{Context, Result};
use std::path::Path;

use crate::fs::stage_store::update_stage;
use crate::models::stage::{Stage, StageStatus};

use super::super::apply_receipt::{apply_reason_change, verdict_receipt, write_marker};
use super::super::close_open_disputes_except_locked;

/// The stage a verdict was applied to, and what that copy held when it was
/// loaded: the fresh on-disk copy is checked against both.
pub(super) struct VerdictStage<'a> {
    pub(super) stage: &'a Stage,
    pub(super) loaded_reason: Option<&'a str>,
    pub(super) loaded_dispute_count: u32,
}

/// Persist the verdict's stage delta and its receipt in one locked stage write.
///
/// Re-applies ONLY the verdict-owned fields onto the FRESH on-disk stage so a
/// concurrent dispute-thread write (e.g. a hold, release or outputs update)
/// or CLI write is not reverted (A-5). The verdict owns: status, the change
/// it made to review_reason (from `loaded_reason`, the reason `stage` was
/// loaded with; see [`apply_reason_change`]), evidence_rounds,
/// and amendments_applied. Amendment policy stays on disk: the amendment
/// transaction already persisted it, and a cached copy could overwrite a
/// newer amendment. The amendment tally is monotonic for the same reason.
///
/// A new round (`dispute_count`, bumped by every filing) or a status change
/// refuses the commit; other writes (hold, release, outputs) are kept.
///
/// `keep` names a session the daemon kept alive because it waits for this
/// verdict. When the verdict re-queues the stage, the write resumes that
/// session instead (`Stage::resume_from_verdict`, decided on the fresh copy,
/// which must still name it), unless the operator holds the fresh copy; every
/// other outcome is written as without it.
pub(super) fn persist_verdict_result(
    work_dir: &Path,
    stage_id: &str,
    dispute_id: u32,
    verdict: &VerdictStage<'_>,
    applied: &Path,
    keep: Option<&str>,
) -> Result<()> {
    let VerdictStage {
        stage,
        loaded_reason,
        loaded_dispute_count,
    } = *verdict;
    let receipt = verdict_receipt(dispute_id);
    let verdict_status = stage.status.clone();
    let verdict_evidence_rounds = stage.tally.evidence_rounds;
    let verdict_amendments_applied = stage.tally.amendments_applied;
    update_stage(stage_id, work_dir, |s| {
        if s.tally.request_receipts.contains_key(&receipt) {
            return Ok(());
        }
        anyhow::ensure!(
            s.status == StageStatus::NeedsAdjudication && s.dispute_count == loaded_dispute_count,
            "stage lifecycle changed while applying dispute {dispute_id}; refusing stale verdict"
        );
        anyhow::ensure!(
            s.tally.request_receipts.len() < 1024,
            "stage receipt capacity exhausted; refusing to lose verdict replay protection"
        );
        match keep {
            Some(session) if verdict_status == StageStatus::Queued && !s.held => {
                s.resume_from_verdict(session)?;
            }
            _ if s.status != verdict_status => s.try_transition(verdict_status.clone())?,
            _ => {}
        }
        apply_reason_change(s, loaded_reason, stage.review_reason.as_deref());
        s.tally.evidence_rounds = verdict_evidence_rounds;
        s.tally.amendments_applied = s.tally.amendments_applied.max(verdict_amendments_applied);
        s.tally.request_receipts.insert(receipt.clone(), dispute_id);
        Ok(())
    })
    .context("save amended stage after verdict apply")?;
    if stage.status == StageStatus::NeedsHumanReview {
        close_open_disputes_except_locked(work_dir, stage_id, Some(dispute_id))?;
    }
    write_marker(applied)?;
    Ok(())
}
