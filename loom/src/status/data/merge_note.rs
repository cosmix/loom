//! The typed block that holds a stage's merge, as `loom status` shows it.

use crate::fs::work_dir::WorkDir;
use crate::git::target_guard::{recorded_hold, Hold, HoldReason};
use crate::git::MergeBlock;
use crate::models::stage::{Stage, StageStatus};

/// The typed block, while the stage is `MergeBlocked` and carries one, as it
/// reads under the hold the target guard record names.
pub(super) fn shown_merge_block(stage: &Stage, work_dir: &WorkDir) -> Option<MergeBlock> {
    if stage.status != StageStatus::MergeBlocked {
        return None;
    }
    let block = stage.merge.block.clone()?;
    if block != MergeBlock::TargetMoved {
        return Some(block);
    }
    Some(under_recorded_hold(block, work_dir))
}

/// `block` under the recorded hold of the configured target. An unreadable
/// record holds every target; a target that cannot be resolved leaves the
/// block as it is.
fn under_recorded_hold(block: MergeBlock, work_dir: &WorkDir) -> MergeBlock {
    let Some(repo_root) = work_dir.main_project_root() else {
        return block;
    };
    let target = match crate::fs::resolve_target_branch_from_config(work_dir.root(), &repo_root) {
        Ok(target) => target,
        Err(error) => {
            tracing::debug!("merge block: cannot resolve the target branch: {error:#}");
            return block;
        }
    };
    let hold = recorded_hold(work_dir.root(), &target).unwrap_or_else(|error| {
        Some(Hold {
            accepted: String::new(),
            observed: String::new(),
            reasons: vec![HoldReason::Unevaluable {
                error: format!("{error:#}"),
            }],
            since: chrono::Utc::now(),
        })
    });
    block.under_hold(&target, hold.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::target_guard::check;
    use crate::git::target_guard::test_support::{commit_file, repo};
    use crate::models::stage::MergeRecord;

    fn blocked(block: MergeBlock) -> Stage {
        Stage {
            status: StageStatus::MergeBlocked,
            merge: MergeRecord {
                block: Some(block),
                ..MergeRecord::default()
            },
            ..Stage::default()
        }
    }

    #[test]
    fn the_block_shows_only_while_the_stage_is_merge_blocked() {
        let repo = repo();
        let work_dir = WorkDir::new(&repo.root).unwrap();
        let mut stage = blocked(MergeBlock::TargetMoved);
        assert_eq!(
            shown_merge_block(&stage, &work_dir),
            Some(MergeBlock::TargetMoved)
        );
        stage.status = StageStatus::Completed;
        assert_eq!(shown_merge_block(&stage, &work_dir), None);
        stage.status = StageStatus::MergeBlocked;
        stage.merge.block = None;
        assert_eq!(shown_merge_block(&stage, &work_dir), None);
    }

    #[test]
    fn a_moved_target_under_a_recorded_hold_needs_the_operator() {
        let repo = repo();
        let work_dir = WorkDir::new(&repo.root).unwrap();
        check(&repo.root, &repo.work, "main").unwrap();
        commit_file(&repo.root, ".claude/settings.json", "{}\n");
        check(&repo.root, &repo.work, "main").unwrap();

        let shown = shown_merge_block(&blocked(MergeBlock::TargetMoved), &work_dir).unwrap();

        assert!(shown.needs_operator(), "{shown}");
        assert!(shown.to_string().contains("loom target status"), "{shown}");
    }
}
