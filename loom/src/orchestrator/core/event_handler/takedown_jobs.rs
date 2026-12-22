//! What a stage takedown does with the stage's host jobs.

use crate::host_verify::{store, test_jobs, JobKind};

use super::super::Orchestrator;

const TAKEN_DOWN: &str = "stage agents taken down";

/// Which host jobs a takedown leaves running. The stage's test jobs end under
/// either: only the agents taken down would read their answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostJobs {
    /// The gate's job is cancelled too.
    Cancel,
    /// A verdict completion that has not ended goes on: it is bound to the
    /// stage, so it needs no session.
    KeepVerdictCompletion,
}

impl Orchestrator {
    /// Cancel the stage's test jobs and its host job: their results would be
    /// for agents this takedown removes. Every takedown, handoff, stall
    /// requeue, park and contract hand-off cancels both; the retirement of a
    /// session that stopped waiting for a verdict completion keeps that run and
    /// cancels the test jobs. The request drain cannot do this: after a handoff the
    /// successor session is live by the next tick. A failure is logged; the
    /// takedown goes on.
    pub(super) fn cancel_host_job(&self, stage_id: &str, jobs: HostJobs) {
        let work_dir = &self.config.work_dir;
        if let Err(error) = test_jobs::cancel_live(work_dir, stage_id, TAKEN_DOWN) {
            tracing::warn!(
                stage = %stage_id,
                error = %format!("{error:#}"),
                "could not cancel the stage's test jobs",
            );
        }
        if jobs == HostJobs::KeepVerdictCompletion
            && matches!(
                store::load_current(work_dir, stage_id),
                Ok(Some(job)) if job.kind == JobKind::VerdictComplete && !job.state.is_terminal()
            )
        {
            return;
        }
        if let Err(error) = crate::host_verify::submit::cancel(work_dir, stage_id, TAKEN_DOWN) {
            tracing::warn!(
                stage = %stage_id,
                error = %format!("{error:#}"),
                "could not cancel the stage's host job",
            );
        }
    }
}
