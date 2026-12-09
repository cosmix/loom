use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use crate::context::worktree_graph::WorktreeGraph;
use crate::git::changes::{changes_since, merge_base};
use crate::verify::review::fingerprint::local_git;

/// Worktree-relative paths the stage changed since `git merge-base HEAD <target_branch>`,
/// sorted: committed, staged, unstaged and untracked-not-ignored.
pub fn stage_changes(worktree: &Path, target_branch: &str) -> Result<Vec<PathBuf>> {
    Ok(merge_base_changes(worktree, target_branch)?.1)
}

/// The merge base [`stage_changes`] measures from, and those changes.
fn merge_base_changes(worktree: &Path, target_branch: &str) -> Result<(String, Vec<PathBuf>)> {
    let git = local_git(worktree)?;
    let base = merge_base(&git, "HEAD", target_branch)
        .with_context(|| format!("finding merge base with {target_branch}"))?;
    let paths = changes_since(&git, &base, None)?;
    Ok((base, paths.into_iter().map(PathBuf::from).collect()))
}

/// What the stage changed since its merge base with the target branch.
pub(super) struct Changes {
    /// The merge base, or why it could not be found.
    pub(super) base: Result<String, String>,
    pub(super) paths: Vec<PathBuf>,
    /// Why the listing fell back to the graph's own changes, if it did.
    pub(super) note: Option<String>,
}

impl Changes {
    /// The [`stage_changes`] of the worktree at `root`. When they cannot be
    /// listed, the files changed since the graph's nearest published base,
    /// with a note.
    pub(super) fn list(root: &Path, graph: &WorktreeGraph, target_branch: &str) -> Self {
        match merge_base_changes(root, target_branch) {
            Ok((base, paths)) => Self {
                base: Ok(base),
                paths,
                note: None,
            },
            Err(error) => Self {
                base: Err(format!("{error:#}")),
                paths: graph.changed.clone(),
                note: Some(format!(
                    "the stage's changes since its merge base with `{target_branch}` could not \
                     be listed ({error:#}); selection uses the files changed since the nearest \
                     published base"
                )),
            },
        }
    }
}
