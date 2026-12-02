//! Project complete stage snapshots into the disposable graph and apply guarded retries.
use super::{recovery::check_retry_eligibility, tick_state::keeps_memory, Orchestrator};
use crate::fs::stage_store::{self, update_stage_at_path};
use crate::models::stage::{Stage, StageStatus};
use anyhow::{Context, Result};
use std::path::Path;

impl Orchestrator {
    /// Sync the graph with persisted stage statuses and return the validated ids in order.
    pub(super) fn sync_graph_with_stage_files(&mut self) -> Result<Vec<String>> {
        let snapshot = self.stage_snapshot()?;
        let target = self.target_branch();
        let mut stage_ids = Vec::with_capacity(snapshot.records.len());
        let mut merge_candidates = Vec::new();
        for (id, (mut stage, path)) in snapshot.records {
            self.abort_if_foreign_plan(&stage);
            if !keeps_memory(&stage.status) {
                self.tick_states.forget_stage(&id);
            }
            stage_ids.push(id);
            if stage.status == StageStatus::Completed && !stage.is_final_merged() {
                self.recover_completed_evidence(&mut stage, &path, &target);
                if !stage.merged {
                    merge_candidates.push(stage.id.clone());
                }
            } else if stage.status == StageStatus::Blocked {
                match self.apply_retry_if_due(&stage, &path) {
                    Ok(updated) => stage = updated,
                    Err(error) => tracing::warn!(
                        stage_id = %stage.id,
                        error = %format!("{error:#}"),
                        "Cannot apply a due retry; keeping the stage Blocked until the next pass"
                    ),
                }
            }
            self.project_stage(&stage)?;
        }
        for id in merge_candidates {
            if self.tick_states.first_merge_retry(&id) {
                let _ = self.try_auto_merge(&id);
                self.reproject_from_file(&id)?;
            }
        }
        self.graph.refresh_ready_status();
        stage_ids.sort_unstable();
        Ok(stage_ids)
    }

    /// Re-project a stage whose file changed during this pass (auto-merge
    /// writes `merged` and may change status) so readiness is computed from
    /// the same state the file-based schedulers see. A failed reload is
    /// logged and skipped; the next pass re-projects it.
    fn reproject_from_file(&mut self, stage_id: &str) -> Result<()> {
        match stage_store::load_stage(stage_id, &self.config.work_dir) {
            Ok(stage) => self.project_stage(&stage),
            Err(error) => {
                tracing::warn!(stage_id, %error, "Cannot reload stage after auto-merge");
                Ok(())
            }
        }
    }

    /// Bring the graph node to Executing after the stage file already is. The
    /// file is authoritative and a session is about to run, so a node that is
    /// not Queued (stale projection) is forced rather than killing the daemon
    /// with the file Executing and no live session.
    pub(super) fn mark_graph_executing(&mut self, stage_id: &str) -> Result<()> {
        if let Err(error) = self.graph.mark_executing(stage_id) {
            tracing::warn!(stage_id, %error, "Graph disagrees with Executing stage file; forcing node");
            self.graph
                .force_status(stage_id, StageStatus::Executing)
                .context("Failed to mark stage as executing in graph")?;
        }
        Ok(())
    }

    fn apply_retry_if_due(&self, stage: &Stage, path: &Path) -> Result<Stage> {
        if !check_retry_eligibility(stage) {
            return Ok(stage.clone());
        }
        update_stage_at_path(&stage.id, path, &self.config.work_dir, |current| {
            if current.status == StageStatus::Blocked && check_retry_eligibility(current) {
                current.try_mark_queued()?;
            }
            Ok(())
        })
    }

    fn project_stage(&mut self, stage: &Stage) -> Result<()> {
        self.graph
            .set_node_outputs(&stage.id, stage.outputs.clone());
        self.graph
            .set_node_merged(&stage.id, stage.merged || stage.is_final_merged());
        match stage.status {
            StageStatus::Queued => {
                if self.graph.mark_queued(&stage.id).is_err() {
                    self.graph
                        .force_status(&stage.id, StageStatus::WaitingForDeps)?;
                }
            }
            StageStatus::Executing => self.sync_resumed_node(&stage.id),
            StageStatus::Completed => {
                if self
                    .graph
                    .get_node(&stage.id)
                    .is_none_or(|node| node.status != StageStatus::Completed)
                {
                    self.graph.mark_completed(&stage.id)?;
                }
            }
            _ => self.graph.mark_status(&stage.id, stage.status.clone())?,
        }
        Ok(())
    }

    /// Mark a `Completed`, not yet merged stage merged when its recorded commit
    /// is already in the accepted target tip. Only reached for stages that are
    /// not final: a final stage is never re-verified (`Stage::is_final_merged`).
    fn recover_completed_evidence(&mut self, stage: &mut Stage, path: &Path, target: &str) {
        let Some(commit) = stage.completed_commit.clone() else {
            return;
        };
        if !self
            .probe_accepted(&stage.id, &commit, target)
            .unwrap_or(false)
        {
            return;
        }
        let result = update_stage_at_path(&stage.id, path, &self.config.work_dir, |current| {
            if current.status == StageStatus::Completed
                && current.completed_commit.as_deref() == Some(commit.as_str())
            {
                current.merged = true;
            }
            Ok(())
        });
        match result {
            Ok(updated) => *stage = updated,
            Err(error) => tracing::warn!(%error, "Cannot save verified merge state"),
        }
    }
}
