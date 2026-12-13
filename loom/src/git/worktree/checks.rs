//! Worktree validation checks
//!
//! Provides functions for checking git availability, worktree support,
//! and worktree validity.

use anyhow::{bail, Context, Result};
use std::path::Path;

use super::operations::list_worktrees;
use crate::models::stage::Stage;

/// Check if git is available
pub fn check_git_available() -> Result<()> {
    git_version().map(|_| ())
}

/// Check if git worktree is supported (git 2.15+)
pub fn check_worktree_support() -> Result<()> {
    if !supports_worktrees(&git_version()?) {
        bail!("Git worktree feature not supported. Requires git 2.15+");
    }
    Ok(())
}

/// The line `git --version` prints, run where there is no repository.
fn git_version() -> Result<String> {
    let output = crate::git::runner::run_git(&["--version"], &std::env::temp_dir())
        .context("Git is not installed or not in PATH")?;

    if !output.status.success() {
        bail!("Git is not working properly");
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn supports_worktrees(version_line: &str) -> bool {
    let Some(version) = version_line.strip_prefix("git version ") else {
        return false;
    };
    let Some(version) = version.split_whitespace().next() else {
        return false;
    };
    let mut parts = version.split('.');
    match (
        parts.next().and_then(|v| v.parse::<u64>().ok()),
        parts.next().and_then(|v| v.parse::<u64>().ok()),
    ) {
        (Some(major), Some(minor)) => (major, minor) >= (2, 15),
        _ => false,
    }
}

/// Check if a worktree exists for a stage
pub fn worktree_exists(stage_id: &str, repo_root: &Path) -> bool {
    let worktree_path = repo_root.join(".worktrees").join(stage_id);
    worktree_path.exists()
}

/// Check if a path is a valid git worktree tracked by the repository
pub fn is_valid_git_worktree(worktree_path: &Path, repo_root: &Path) -> Result<bool> {
    let worktrees = list_worktrees(repo_root)?;

    // Canonicalize paths for comparison to handle symlinks and relative paths
    let worktree_canonical = worktree_path.canonicalize().ok();

    for wt in worktrees {
        let wt_canonical = wt.path.canonicalize().ok();

        // Compare canonical paths if available, otherwise compare as-is
        let paths_match = match (&worktree_canonical, &wt_canonical) {
            (Some(a), Some(b)) => a == b,
            _ => wt.path == worktree_path,
        };

        if paths_match {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Get the path to a worktree
pub fn get_worktree_path(stage_id: &str, repo_root: &Path) -> std::path::PathBuf {
    repo_root.join(".worktrees").join(stage_id)
}

/// The worktree `stage` runs in: the id its record names, else its stage id,
/// validated before it names a path under `repo_root`.
pub fn stage_worktree_path(stage: &Stage, repo_root: &Path) -> Result<std::path::PathBuf> {
    let worktree_id = stage.worktree.as_deref().unwrap_or(&stage.id);
    crate::validation::validate_id(worktree_id)
        .with_context(|| format!("invalid worktree id '{worktree_id}'"))?;
    Ok(get_worktree_path(worktree_id, repo_root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_worktree_versions() {
        assert!(supports_worktrees("git version 2.15.0"));
        assert!(!supports_worktrees("git version 2.14.9"));
        assert!(supports_worktrees("git version 2.39.3 (Apple Git-146)"));
        assert!(supports_worktrees("git version 3.0.1"));
        assert!(!supports_worktrees("garbage"));
    }

    #[test]
    fn test_get_worktree_path() {
        let repo_root = Path::new("/home/user/repo");
        let path = get_worktree_path("stage-1", repo_root);
        assert_eq!(
            path,
            std::path::PathBuf::from("/home/user/repo/.worktrees/stage-1")
        );
    }
}
