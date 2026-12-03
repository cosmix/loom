use anyhow::Result;
use chrono::Utc;

mod checks;
mod defaults;
pub mod dispute_budgets;
mod implementers;
mod issue_history;
mod merge_block;
mod methods;
mod persisted;
pub mod phases;
mod sandbox_config;
pub(crate) mod shared_fields;
mod status_display;
mod transitions;
mod types;
mod verdict_completion;
mod verification_status;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod phases_contract_tests;

// The frozen contract builds its stage by assigning `status` to `Stage::default()`.
#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod adjudication_reason_contract_tests;

#[cfg(test)]
mod phases_tests;

pub use checks::{AcceptanceCriterion, PlanIdentity, TruthCheck, WiringCheck};
pub use dispute_budgets::DisputeTally;
pub use implementers::{Implementer, Implementers};
pub use issue_history::{disposition_of_ending, IssueDisposition, IssueKind, StageIssue};
pub use merge_block::MergeRecord;
pub use sandbox_config::{
    CommandConfinement, FilesystemConfig, LinuxConfig, NetworkConfig, StageSandboxConfig,
};
pub use types::{
    DeadCodeCheck, ExecutionMode, PermissionMode, RegressionTest, Stage, StageOutput, StageStatus,
    StageType, StatusBucket, SuccessCriteria, WiringTest, ALLOWED_REASONING_EFFORTS,
};

/// Default timeout before a stage session is considered hung.
pub const DEFAULT_HUNG_TIMEOUT_SECS: u64 = 300;

impl Stage {
    /// Attempt to transition the stage to a new status with validation.
    ///
    /// This is the primary method for changing stage status. It validates
    /// that the transition is allowed before applying it.
    ///
    /// # Arguments
    /// * `new_status` - The target status to transition to
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if the transition is invalid
    pub fn try_transition(&mut self, new_status: StageStatus) -> Result<()> {
        let validated_status = self.status.try_transition(new_status)?;
        let from = std::mem::replace(&mut self.status, validated_status);
        self.retire_issues_of(&from);
        self.updated_at = Utc::now();
        Ok(())
    }

    /// Force the stage into `status`, bypassing transition validation.
    ///
    /// This is the **single sanctioned** direct-assignment API. Every place that
    /// previously caught a `try_transition` error and assigned `stage.status`
    /// directly should route through here so the bypass is uniform and visible.
    ///
    /// A forced assignment means the transition was deemed illegal by the state
    /// machine yet applied anyway — usually because a recovery/failure path knows
    /// better than the table, or papers over a caller whose mental model is wrong.
    /// Either way it is noteworthy, so it logs at `tracing::error!` with the stage
    /// id, the from/to statuses, and the caller-supplied `reason`. Prefer adding a
    /// legal edge to `can_transition_to` (and using `try_mark_*`) over forcing.
    ///
    /// # Arguments
    /// * `status` - The status to assign unconditionally
    /// * `reason` - Why the forced assignment is being made (logged)
    pub fn force_status_with_reason(&mut self, status: StageStatus, reason: &str) {
        let from = self.status.clone();
        tracing::error!(
            stage_id = %self.id,
            from = %from,
            to = %status,
            reason = %reason,
            "Forced stage status assignment bypassing transition validation"
        );
        self.status = status;
        self.retire_issues_of(&from);
        self.updated_at = Utc::now();
    }

    /// Stamp `completed_at` now and `duration_secs` from `started_at`.
    fn stamp_completed(&mut self) {
        let now = Utc::now();
        self.completed_at = Some(now);
        if let Some(start) = self.started_at {
            self.duration_secs = Some(now.signed_duration_since(start).num_seconds());
        }
    }

    /// Complete the stage with validation.
    ///
    /// Computes and stores `duration_secs` from `started_at` to completion.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_complete(&mut self, reason: Option<String>) -> Result<()> {
        self.try_transition_to_completed()?;
        self.close_reason = reason;
        self.stamp_completed();
        Ok(())
    }

    /// Mark the stage as needing handoff with validation.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_mark_needs_handoff(&mut self) -> Result<()> {
        self.try_transition(StageStatus::NeedsHandoff)
    }

    /// Mark the stage as queued with validation.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_mark_queued(&mut self) -> Result<()> {
        self.try_transition(StageStatus::Queued)
    }

    /// Mark the stage as executing with validation.
    ///
    /// Sets `started_at` timestamp if not already set (preserves original
    /// start time across retries).
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_mark_executing(&mut self) -> Result<()> {
        self.try_transition(StageStatus::Executing)?;
        // Only set started_at on first execution (preserve across retries)
        if self.started_at.is_none() {
            self.started_at = Some(Utc::now());
        }
        Ok(())
    }

    /// Mark the stage as waiting for input with validation.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_mark_waiting_for_input(&mut self) -> Result<()> {
        self.try_transition(StageStatus::WaitingForInput)
    }

    /// Mark the stage as blocked, banking the running attempt into `execution_secs`
    /// (the next `begin_attempt` would discard it). `Err` if the transition is invalid.
    pub fn try_mark_blocked(&mut self) -> Result<()> {
        self.try_transition(StageStatus::Blocked)?;
        self.accumulate_attempt_time(Utc::now());
        Ok(())
    }

    /// Mark the stage as skipped with validation.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_skip(&mut self, reason: Option<String>) -> Result<()> {
        self.try_transition(StageStatus::Skipped)?;
        self.close_reason = reason;
        Ok(())
    }

    /// Mark the stage as completed with failures (acceptance criteria failed).
    ///
    /// This indicates the stage finished executing but acceptance criteria failed.
    /// The stage can be retried by transitioning back to Executing.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_complete_with_failures(&mut self) -> Result<()> {
        self.try_transition(StageStatus::CompletedWithFailures)
    }

    /// Request human review for this stage.
    ///
    /// Transitions from Executing to NeedsHumanReview and records the reason.
    ///
    /// # Arguments
    /// * `reason` - Why the stage needs human review
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_request_human_review(&mut self, reason: String) -> Result<()> {
        self.try_transition(StageStatus::NeedsHumanReview)?;
        self.replace_review_reason(reason);
        Ok(())
    }

    /// Approve human review: NeedsHumanReview to Queued. The caller refuses
    /// while a worker session is live (`live_worker_sessions`), which the
    /// executor would adopt instead of spawning a fresh session. Entering
    /// `Queued` archives the review reason and any failure into `issue_history`.
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_approve_review(&mut self) -> Result<()> {
        self.try_transition(StageStatus::Queued)
    }

    /// Reject human review and block the stage.
    ///
    /// Transitions from NeedsHumanReview to Blocked and updates the review reason.
    ///
    /// # Arguments
    /// * `reason` - Why the review was rejected
    ///
    /// # Returns
    /// `Ok(())` if the transition succeeded, `Err` if invalid
    pub fn try_reject_review(&mut self, reason: String) -> Result<()> {
        self.try_transition(StageStatus::Blocked)?;
        self.replace_review_reason(reason);
        Ok(())
    }

    /// Request adjudication for a disputed acceptance, wiring or wiring-test entry.
    ///
    /// Transitions to NeedsAdjudication. From `Executing` this is a
    /// direct transition; from `CompletedWithFailures` the stage steps
    /// through `Executing` first, as required by the state machine.
    ///
    /// `reason` is recorded in `review_reason` for now — the
    /// authoritative copy lives in `request.md` written by the daemon.
    pub fn try_request_adjudication(&mut self, reason: Option<String>) -> Result<()> {
        match self.status {
            StageStatus::Executing => {
                self.try_transition(StageStatus::NeedsAdjudication)?;
            }
            StageStatus::CompletedWithFailures => {
                // Two-step: CompletedWithFailures → Executing →
                // NeedsAdjudication, mirroring the existing dispute path.
                self.try_transition(StageStatus::Executing)?;
                self.try_transition(StageStatus::NeedsAdjudication)?;
            }
            _ => {
                // Defer to the state machine for the bail message.
                self.try_transition(StageStatus::NeedsAdjudication)?;
            }
        }
        if let Some(r) = reason {
            self.replace_review_reason(r);
        }
        Ok(())
    }
}
