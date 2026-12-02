//! Sync queued status from the execution graph back to stage files.

use std::path::Path;

use anyhow::Result;

use crate::fs::stage_store::update_stage_at_path;
use crate::models::stage::{Stage, StageStatus};

use super::recovery::load_stage_at_path;
use super::recovery_guards;
use super::tick_state::SkipReason;
use super::Orchestrator;

impl Orchestrator {
    /// Sync queued status from the graph back to stage files so they reflect
    /// when dependencies are satisfied.
    pub(super) fn sync_queued_status_to_files(&mut self) -> Result<()> {
        let snapshot = self.stage_snapshot()?;
        let queued_stage_ids = snapshot.ready_ids();

        let target_branch = self.target_branch();

        // For each queued stage, update the file if it's still WaitingForDeps
        for stage_id in queued_stage_ids {
            let (_, stage_path) = &snapshot.records[&stage_id];
            self.sync_one_queued_stage(&stage_id, stage_path, &target_branch);
        }

        Ok(())
    }

    /// Reconcile a single queued stage's file against the graph's verdict,
    /// re-checking its own dependencies before writing `Queued`.
    fn sync_one_queued_stage(&mut self, stage_id: &str, stage_path: &Path, target_branch: &str) {
        // A stale graph can consider a stage ready while the FILE's own
        // dependencies are unmet (e.g. after `.loom/work` was recreated
        // for a different plan under a running daemon). Load once here
        // to re-check with the same guard the spawn path uses — the
        // `update_stage_at_path` closure below cannot borrow `self` to
        // run that check itself.
        let current = match load_stage_at_path(stage_path) {
            Ok(stage) => stage,
            Err(error) => {
                tracing::error!(
                    stage_id = %stage_id,
                    %error,
                    "Failed to load stage during queued-status sync; skipping (corrupt stage file?)"
                );
                return;
            }
        };

        if current.status == StageStatus::WaitingForDeps
            && !self.park_if_dependencies_unmet(stage_id, &current, target_branch)
        {
            return;
        }

        let updated = update_stage_at_path(stage_id, stage_path, &self.config.work_dir, |stage| {
            if stage.status == StageStatus::WaitingForDeps {
                stage.try_mark_queued()?;
            }
            Ok(())
        });
        match updated {
            Ok(stage) if stage.status != StageStatus::Queued => {
                if let Err(error) = self.graph.mark_status(stage_id, stage.status.clone()) {
                    tracing::warn!(
                        stage_id = %stage_id,
                        %error,
                        "Failed to sync concurrently updated queued-stage status"
                    );
                }
            }
            Ok(_) => {}
            Err(error) => tracing::error!(
                stage_id = %stage_id,
                %error,
                "Failed to update stage during queued-status sync; skipping (corrupt stage file?)"
            ),
        }
    }

    /// Re-check `current`'s own dependencies before letting the caller write
    /// `Queued` into its file. Returns `true` when it is safe to proceed
    /// with the write; `false` when the stage was parked at `WaitingForDeps`
    /// (dependencies unmet) or the check itself failed.
    fn park_if_dependencies_unmet(
        &mut self,
        stage_id: &str,
        current: &Stage,
        target_branch: &str,
    ) -> bool {
        match recovery_guards::queued_writeback_verdict(
            current,
            &self.config.work_dir,
            &self.config.repo_root,
            target_branch,
        ) {
            recovery_guards::QueuedWriteback::Write => true,
            recovery_guards::QueuedWriteback::DependenciesUnmet => {
                if self
                    .tick_states
                    .first_skip_log(stage_id, SkipReason::QueuedWriteback)
                {
                    tracing::warn!(
                        stage_id = %stage_id,
                        "Execution graph considers stage ready but its stage file's \
                         dependencies are not complete and merged; leaving the file \
                         WaitingForDeps"
                    );
                }
                if let Err(error) = self
                    .graph
                    .force_status(stage_id, StageStatus::WaitingForDeps)
                {
                    tracing::warn!(
                        stage_id = %stage_id,
                        %error,
                        "Failed to park stage at WaitingForDeps after a failed \
                         queued-writeback dependency re-check"
                    );
                }
                false
            }
            recovery_guards::QueuedWriteback::CheckFailed(error) => {
                tracing::warn!(
                    stage_id = %stage_id,
                    %error,
                    "Dependency re-check errored during queued-status sync; skipping \
                     this stage this tick"
                );
                false
            }
        }
    }
}
