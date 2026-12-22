//! The guards that keep the spawn loop from starting a merge resolver: one that
//! may already run, and a branch or worktree it could not work without.

use crate::git::cleanup::branch_exists_strict;
use crate::orchestrator::core::Orchestrator;
use crate::orchestrator::signals::find_live_merge_session_for_stage;
use crate::orchestrator::terminal::backend::merge_resolver_worktree;

impl Orchestrator {
    /// Returns true when a merge signal names a live resolver for `stage_id`,
    /// or — after routing the stage to `NeedsHumanReview` — when a merge
    /// signal that cannot be read cannot be attributed to a stage either. It
    /// is then unknown whether a resolver is running: spawning could put a
    /// second one in the stage worktree, and waiting would never end, since
    /// only the daemon writes merge signals while it runs and nothing repairs
    /// a broken one.
    pub(super) fn signalled_resolver_blocks_spawn(&mut self, stage_id: &str) -> bool {
        let error = match find_live_merge_session_for_stage(stage_id, &self.config.work_dir) {
            Ok(live) => return live.is_some(),
            Err(error) => error,
        };
        let steps = self.manual_merge_steps(stage_id);
        let reason = format!(
            "merge resolver not spawned; {steps}. Could not tell whether one is already \
             running: {error:#}"
        );
        self.route_merge_stage_to_review(stage_id, reason, None);
        true
    }

    /// Returns true — after routing `stage_id` to `NeedsHumanReview` — when
    /// the stage branch `branch` or the target branch `target` does not
    /// exist: no resolver can merge it, and no retry brings it back. A missing
    /// stage branch is never taken as merged; that is the phantom-merge risk
    /// `MergeState::BranchMissing` guards against. A check that fails falls
    /// through to the spawn, whose git failures are retried each tick.
    pub(super) fn missing_branch_blocks_spawn(
        &mut self,
        stage_id: &str,
        branch: &str,
        target: &str,
    ) -> bool {
        for (role, name) in [("branch", branch), ("target branch", target)] {
            match branch_exists_strict(name, &self.config.repo_root) {
                Ok(true) => {}
                Ok(false) => {
                    let steps = self.manual_merge_steps(stage_id);
                    let reason = format!("{role} {name} is missing; restore it, then {steps}");
                    self.route_merge_stage_to_review(stage_id, reason, None);
                    return true;
                }
                Err(error) => tracing::warn!(
                    stage_id = %stage_id,
                    branch = %name,
                    %error,
                    "Failed to check that a merge branch exists; attempting the resolver spawn"
                ),
            }
        }
        false
    }

    /// Returns true — after routing `stage_id` to `NeedsHumanReview` — when
    /// the stage worktree `.worktrees/<id>` is missing or is no real
    /// directory: the resolver works there, so none can spawn until it is
    /// restored or the merge is done by hand. The reason says which.
    pub(super) fn missing_worktree_blocks_spawn(&mut self, stage_id: &str) -> bool {
        let Err(error) = merge_resolver_worktree(&self.config.repo_root, stage_id) else {
            return false;
        };
        let steps = self.manual_merge_steps(stage_id);
        let reason = format!(
            "merge resolver not spawned; restore the worktree .worktrees/{stage_id} or merge by \
             hand, then {steps}. {error:#}"
        );
        self.route_merge_stage_to_review(stage_id, reason, None);
        true
    }
}
