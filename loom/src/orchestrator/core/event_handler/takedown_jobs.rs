//! What a stage takedown does with the stage's host job.

use crate::host_verify::{store, JobKind};

use super::super::Orchestrator;

/// Which host jobs a takedown leaves running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostJobs {
    /// Every job is cancelled.
    Cancel,
    /// A verdict completion that has not ended goes on: it is bound to the
    /// stage, so it needs no session.
    KeepVerdictCompletion,
}

impl Orchestrator {
    /// Cancel the stage's host job: its result would be for agents this
    /// takedown removes. Every takedown, handoff, stall requeue, park and
    /// contract hand-off cancels; only the retirement of a session that
    /// stopped waiting for a verdict completion keeps that run. A failure is
    /// logged; the takedown goes on.
    pub(super) fn cancel_host_job(&self, stage_id: &str, jobs: HostJobs) {
        let work_dir = &self.config.work_dir;
        if jobs == HostJobs::KeepVerdictCompletion
            && matches!(
                store::load_current(work_dir, stage_id),
                Ok(Some(job)) if job.kind == JobKind::VerdictComplete && !job.state.is_terminal()
            )
        {
            return;
        }
        let cancelled =
            crate::host_verify::submit::cancel(work_dir, stage_id, "stage agents taken down");
        if let Err(error) = cancelled {
            tracing::warn!(
                stage = %stage_id,
                error = %format!("{error:#}"),
                "could not cancel the stage's host job",
            );
        }
    }
}
