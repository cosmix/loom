//! `loom test` on the orchestrator tick: requests of the stages' workers are
//! claimed before the host-job runner's pass, and ended test jobs are
//! answered after it.

use super::Orchestrator;
use crate::git::worktree::add_settings_local_to_worktree_gitignore;
use crate::host_verify::test_jobs::{drain, publish};

/// Kept with the log-once keys: the exclude patterns are written once per run.
const EXCLUDES_WRITTEN: &str = "test-request-excludes";

impl Orchestrator {
    /// Claim the test requests of every live stage and queue their jobs.
    pub(in crate::orchestrator::core) fn drain_test_requests(&mut self, stage_ids: &[String]) {
        self.exclude_request_names();
        let report = drain::drain_request_dirs(
            &self.config.work_dir,
            &self.config.repo_root,
            stage_ids,
            &|session| self.liveness.is_alive(session),
        );
        if report != drain::DrainReport::default() {
            tracing::info!(
                claimed = report.claimed,
                refused = report.refused,
                removed = report.removed,
                "Drained test requests"
            );
        }
    }

    /// Publish the result of every ended test job into its request directory.
    pub(in crate::orchestrator::core) fn publish_test_results(&mut self, stage_ids: &[String]) {
        let published =
            publish::publish_ended(&self.config.work_dir, &self.config.repo_root, stage_ids);
        if published > 0 {
            tracing::info!(published, "Published test job results");
        }
    }

    /// Hide the request names from git in worktrees created before loom wrote
    /// these patterns; they live in the git directory every worktree shares.
    fn exclude_request_names(&mut self) {
        if !self
            .spool_drain_error_logged
            .insert(EXCLUDES_WRITTEN.to_string())
        {
            return;
        }
        if let Err(error) = add_settings_local_to_worktree_gitignore(&self.config.repo_root) {
            tracing::warn!(
                error = %format!("{error:#}"),
                "Cannot write the exclude patterns of the test request names"
            );
        }
    }
}

#[cfg(test)]
#[path = "test_requests_tests.rs"]
mod tests;
