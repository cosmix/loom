//! The one function the merge's two deciding callers use to resolve a
//! conflict without a session.

use std::path::Path;

use anyhow::Result;

use super::index_conflict::merge_tree_resolving_index;
use super::regenerated_store::{lookup, tree_exists, StoreKey, StoredOutcome};
use super::tree::{rev_parse, TreeMerge};

/// [`merge_tree_resolving_index`], then a stored regenerated tree for the
/// exact merge.
pub fn resolve_conflicts(
    repo: &Path,
    work_dir: &Path,
    target: &str,
    branch: &str,
) -> Result<TreeMerge> {
    let (Ok(target_id), Ok(branch_id)) = (rev_parse(repo, target), rev_parse(repo, branch)) else {
        return merge_tree_resolving_index(repo, target, branch);
    };
    // Merge-tree includes the supplied revision strings in conflict markers.
    let merged = merge_tree_resolving_index(repo, &target_id, &branch_id)?;
    let TreeMerge::Conflict { tree, .. } = &merged else {
        return Ok(merged);
    };
    let key = StoreKey {
        target: &target_id,
        branch: &branch_id,
        conflict: tree,
    };
    if let Some(StoredOutcome::Resolved { tree }) = lookup(work_dir, key) {
        if tree_exists(repo, &tree) {
            tracing::debug!(target = %target_id, branch = %branch_id, %tree, "using stored regenerated merge tree");
            return Ok(TreeMerge::Clean { tree });
        }
    }
    Ok(merged)
}

#[cfg(test)]
mod tests;
