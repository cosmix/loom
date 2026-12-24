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

/// [`get_worktree_path`] for creating, reusing or running a command in the
/// worktree, which may not exist yet. Refuses a `.worktrees`, or an entry for
/// the stage in it, that is anything but a real directory.
///
/// A tree is confined as a stage worktree when its canonical parent is named
/// `.worktrees` (`verify::criteria`), and a command confined to the main
/// checkout can leave a link there while the directory is absent.
pub fn real_worktree_path(stage_id: &str, repo_root: &Path) -> Result<std::path::PathBuf> {
    refuse_redirected(repo_root, ".worktrees")?;
    refuse_redirected(&repo_root.join(".worktrees"), stage_id)?;
    Ok(get_worktree_path(stage_id, repo_root))
}

/// Create the directory `path` when nothing is there, replacing a sandbox
/// placeholder ([`remove_sandbox_placeholder`]). Any other entry is left as it
/// is, a link included, for the caller to judge.
///
/// A path a session is denied to write has to exist when the session starts:
/// the sandbox leaves an empty file on the host where a denied path was absent.
pub(crate) fn ensure_denied_dir(path: &Path) -> Result<()> {
    remove_sandbox_placeholder(path)?;
    match std::fs::create_dir(path) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            Err(error).with_context(|| format!("cannot create {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Remove `path` when it is an empty regular file, which is what a session's
/// sandbox leaves where loom needs a directory. A file with content is kept.
pub(crate) fn remove_sandbox_placeholder(path: &Path) -> Result<()> {
    let empty_file = path
        .symlink_metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() == 0);
    if !empty_file {
        return Ok(());
    }
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot remove the empty file {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Refuse `<parent>/<name>` when it exists and is not a real directory of
/// exactly that name. The canonical comparison also refuses another spelling
/// on a file system that ignores case (`.Worktrees`).
fn refuse_redirected(parent: &Path, name: &str) -> Result<()> {
    let path = parent.join(name);
    let meta = match path.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        found => found.with_context(|| format!("cannot inspect {}", path.display()))?,
    };
    if !meta.is_dir() || path.canonicalize()? != parent.canonicalize()?.join(name) {
        bail!(
            "{} is not a real directory; loom keeps no stage worktree behind it. Inspect it, then remove or rename it so loom can use a real directory there, and retry",
            path.display()
        );
    }
    Ok(())
}

/// The worktree `stage` runs in: the id its record names, else its stage id,
/// validated before it names a path under `repo_root` ([`real_worktree_path`]).
pub fn stage_worktree_path(stage: &Stage, repo_root: &Path) -> Result<std::path::PathBuf> {
    let worktree_id = stage.worktree.as_deref().unwrap_or(&stage.id);
    crate::validation::validate_id(worktree_id)
        .with_context(|| format!("invalid worktree id '{worktree_id}'"))?;
    real_worktree_path(worktree_id, repo_root)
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
