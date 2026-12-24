//! Worktree resolution and knowledge-stage sandbox/hook setup for spawn.
//!
//! A stage branch cut from the target starts at the tip the target guard
//! accepted, so a spawn during a hold does not inherit the move; while the
//! guard record cannot be read, the spawn waits.

use std::path::Path;

use anyhow::{Context, Result};

use crate::git;
use crate::git::target_guard;
use crate::git::BaseBranchError;
use crate::host_verify::results;
use crate::models::failure::FailureType;
use crate::models::stage::Stage;
use crate::orchestrator::scheduling_report::BlockReason;

use super::stage_block::StageBlock;
use super::tick_state::SkipReason;
use super::Orchestrator;

fn forget_for_new_worktree(work_dir: &Path, stage_id: &str) -> Result<()> {
    results::forget(work_dir, stage_id)
        .context("cannot drop the recorded gate results of the stage")?;
    if let Err(error) = crate::unit_claims::forget(work_dir, stage_id) {
        eprintln!("Warning: could not forget the unit claims of stage '{stage_id}': {error:#}");
    }
    crate::units::queue::discard(work_dir, stage_id)
        .context("cannot drop the unit queue of the stage")?;
    Ok(())
}

impl Orchestrator {
    /// Resolve the base branch for a worktree-backed stage.
    ///
    /// Routes on the *typed* `BaseBranchError` variant rather than matching
    /// substrings of the error text (A-13): rewording a message can no
    /// longer silently reclassify a handled condition into a propagated
    /// error that exits the orchestrator loop.
    ///
    /// Returns `Ok(None)` for a transient scheduling condition — retry next
    /// poll, not an error. A real `BaseBranchError::Other` still propagates.
    pub(super) fn resolve_stage_base_branch(
        &mut self,
        stage_id: &str,
        stage: &Stage,
    ) -> Result<Option<git::ResolvedBase>> {
        let target = self.target_branch();
        match git::resolve_base_branch(
            stage_id,
            &stage.dependencies,
            &self.graph,
            &self.config.repo_root,
            Some(&target),
        ) {
            Ok(resolved) => Ok(Some(resolved)),
            Err(BaseBranchError::SchedulingNotReady(msg)) => {
                // Transient — skip this cycle, retry on the next poll.
                // This condition can persist across many polls while queued.
                if self
                    .tick_states
                    .first_skip_log(stage_id, SkipReason::SchedulingError)
                {
                    tracing::warn!(
                        stage_id = %stage_id,
                        reason = %msg,
                        "Stage skipped due to scheduling error; will retry each poll"
                    );
                }
                self.spawn_blocks.insert(
                    stage_id.to_string(),
                    BlockReason::SchedulingNotReady { detail: msg },
                );
                Ok(None)
            }
            Err(BaseBranchError::Other(e)) => Err(e)
                .with_context(|| format!("Failed to resolve base branch for stage: {stage_id}")),
        }
    }

    /// Resolve the base branch and create (or reuse) the worktree for a
    /// worktree-backed stage, BEFORE the stage is marked Executing.
    ///
    /// A new stage branch based on the target starts at the tip the target
    /// guard accepted: while the target is held, that is not its live tip.
    /// When the guard record cannot be read the spawn waits rather than
    /// starting from the live tip.
    ///
    /// Returns `Ok(None)` if the spawn should stop here without an error —
    /// either a transient scheduling condition (see
    /// `resolve_stage_base_branch`), an unreadable guard record, or a
    /// worktree failure that has already marked the stage Blocked.
    pub(super) fn resolve_worktree(
        &mut self,
        stage_id: &str,
        stage: &Stage,
    ) -> Result<Option<(git::ResolvedBase, crate::models::worktree::Worktree)>> {
        let Some(resolved) = self.resolve_stage_base_branch(stage_id, stage)? else {
            return Ok(None);
        };
        let Some(start_point) = self.worktree_start_point(stage_id, &resolved) else {
            return Ok(None);
        };

        // `get_or_create_worktree` reuses only a registered worktree and
        // replaces an empty leftover directory, so a directory that exists is
        // not proof that the checkout is the one the results belong to.
        let worktree_path = self.config.repo_root.join(".worktrees").join(stage_id);
        let existed = worktree_path.join(".git").exists()
            && git::worktree::is_valid_git_worktree(&worktree_path, &self.config.repo_root)
                .unwrap_or(false);
        let worktree = git::get_or_create_worktree(
            stage_id,
            &self.config.repo_root,
            Some(resolved.branch_name()),
            start_point.as_deref(),
        );
        let worktree = match worktree {
            Ok(wt) if !existed => {
                forget_for_new_worktree(&self.config.work_dir, stage_id).map(|()| wt)
            }
            other => other,
        };
        let worktree = match worktree {
            Ok(wt) => wt,
            Err(e) => {
                let err_msg = format!("{e:#}");
                eprintln!("Stage '{stage_id}' blocked due to worktree error: {err_msg}");

                // Stage is Queued here and may transition directly to Blocked.
                self.block_stage(
                    stage_id,
                    StageBlock::new(FailureType::InfrastructureError, vec![err_msg]),
                );
                return Ok(None);
            }
        };

        Ok(Some((resolved, worktree)))
    }

    /// Start point for the stage branch: the guard-accepted target tip for a
    /// target base, `None` for a branch base. The outer `None` means the guard
    /// record is unreadable, the target is held and the spawn waits.
    fn worktree_start_point(
        &mut self,
        stage_id: &str,
        resolved: &git::ResolvedBase,
    ) -> Option<Option<String>> {
        match resolved {
            git::ResolvedBase::Main(target) => {
                match target_guard::accepted_tip(&self.config.work_dir, target) {
                    Ok(tip) => Some(tip),
                    Err(error) => {
                        // Fail closed: cutting the branch from the live tip
                        // could start it from an unreviewed commit.
                        if self
                            .tick_states
                            .first_skip_log(stage_id, SkipReason::TargetGuardRecord)
                        {
                            eprintln!(
                                "Warning: cannot read the target guard record for stage \
                                 '{stage_id}': {error:#}; the spawn waits"
                            );
                            tracing::warn!(%stage_id, %error, "target guard record unreadable");
                        }
                        // An unreadable record holds the target (Unevaluable).
                        self.spawn_blocks
                            .insert(stage_id.to_string(), BlockReason::TargetHeld);
                        None
                    }
                }
            }
            git::ResolvedBase::Branch(_) => Some(None),
        }
    }

    /// Merge and re-validate this knowledge stage's sandbox config at spawn
    /// time, then create the directories it grants
    /// ([`Self::settle_missing_grants`]). Writes no settings: the capsule built
    /// for the session (`launch/session_settings.rs`) carries the resolved
    /// config, not the main repo's `.claude/settings.local.json`.
    ///
    /// Returns `Ok(false)` if the stage was marked Blocked instead (invalid
    /// config); the caller should return without spawning.
    pub(super) fn validate_knowledge_sandbox(
        &mut self,
        stage: &Stage,
        stage_id: &str,
    ) -> Result<bool> {
        // Defense-in-depth: re-validate at spawn time even for knowledge
        // stages. An invalid config means the session's security boundary
        // cannot be installed, which is exactly what `SandboxSetupFailure`
        // means.
        let merged_sandbox = match crate::sandbox::preflight::resolve_spawn_policy(
            &self.config.sandbox_config,
            stage,
        ) {
            Ok(merged) => merged,
            Err(e) => {
                let err_msg = format!("{e:#}");
                eprintln!(
                    "Knowledge stage '{stage_id}' blocked: invalid sandbox config at spawn: {err_msg}"
                );
                self.block_stage(
                    stage_id,
                    StageBlock::new(FailureType::SandboxSetupFailure, vec![err_msg]),
                );
                return Ok(false);
            }
        };
        self.settle_missing_grants(&merged_sandbox, stage_id, &self.config.repo_root);
        Ok(true)
    }

    /// Validate this knowledge stage's sandbox config and confirm its hooks
    /// directory exists.
    ///
    /// Returns `Ok(false)` if the stage was marked Blocked instead (invalid
    /// sandbox config or hook install failure); the caller should return
    /// without spawning.
    pub(super) fn setup_knowledge_sandbox_and_hooks(
        &mut self,
        stage: &Stage,
        stage_id: &str,
        session_id: &str,
    ) -> Result<bool> {
        if !self.validate_knowledge_sandbox(stage, stage_id)? {
            return Ok(false);
        }
        Ok(self.require_stage_hooks(stage_id, session_id))
    }
}

#[cfg(test)]
mod tests;
