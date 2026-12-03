//! Work directory integrity validation
//!
//! This module provides validation to detect and prevent corruption of the
//! state directory, particularly from accidental commits of a work-directory
//! symlink in worktrees. It inspects `<repo>/.loom/work` via [`state_dir`].

use anyhow::{bail, Result};
use std::path::{Path, PathBuf};

/// The state directory's path as messages name it.
const DISPLAY_PATH: &str = ".loom/work";

/// The state directory the checks in this module inspect: `<repo>/.loom/work`.
///
/// Unlike `work_dir::workspace_at`, which keys on `config.toml` because it is
/// choosing a *workspace* to read state from, this module inspects the
/// directory's physical SHAPE — including corrupted shapes (a broken
/// symlink, a stray file) that leave `config.toml` unreadable or missing — so
/// keying on `config.toml` here would make the detector blind to exactly the
/// corruption it exists to catch. Naming `.loom/work` itself, never a bare
/// `.loom/`, keeps `.loom/cache/` (written by `loom map`) from registering as
/// a workspace.
pub fn state_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(".loom").join("work")
}

/// State of the state directory (`.loom/work`, see [`state_dir`])
#[derive(Debug, Clone, PartialEq)]
pub enum WorkDirState {
    /// The state directory is a regular directory (correct state for main repo)
    Directory,
    /// The state directory is a symlink (correct state for worktrees)
    Symlink { target: String },
    /// The state directory does not exist
    Missing,
    /// The state directory exists but is neither directory nor symlink (corrupted)
    Invalid,
}

impl std::fmt::Display for WorkDirState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkDirState::Directory => write!(f, "directory"),
            WorkDirState::Symlink { target } => write!(f, "symlink -> {}", target),
            WorkDirState::Missing => write!(f, "missing"),
            WorkDirState::Invalid => write!(f, "invalid"),
        }
    }
}

/// Check the current state of the state directory (`.loom/work`, see
/// [`state_dir`])
///
/// # Arguments
/// * `repo_root` - Path to the repository root
///
/// # Returns
/// The current state of the resolved state directory
pub fn check_work_dir_state(repo_root: &Path) -> WorkDirState {
    let work_path = state_dir(repo_root);

    // Both checks are required: `exists()` follows a symlink and reports
    // false for a BROKEN one, which is precisely the corruption this module
    // exists to detect — `is_symlink()` catches it without following.
    if !work_path.exists() && !work_path.is_symlink() {
        return WorkDirState::Missing;
    }

    if work_path.is_symlink() {
        let target = std::fs::read_link(&work_path)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        return WorkDirState::Symlink { target };
    }

    if work_path.is_dir() {
        return WorkDirState::Directory;
    }

    WorkDirState::Invalid
}

/// Check if we're currently in a worktree (not the main repository)
///
/// # Arguments
/// * `current_dir` - Current working directory
///
/// # Returns
/// true if in a worktree, false if in main repo
pub fn is_in_worktree(current_dir: &Path) -> bool {
    let path_str = current_dir.to_string_lossy();
    path_str.contains(".worktrees/")
}

/// Validate that the state directory is in the expected state
///
/// In the main repository, the state directory should be a directory. In a
/// worktree, it should be a symlink. The directory inspected is
/// `.loom/work` (see [`state_dir`]).
///
/// This function is called during `loom init` and `loom run` to detect
/// potential corruption from committed work-directory symlinks.
///
/// # Arguments
/// * `repo_root` - Path to the repository root
///
/// # Returns
/// * `Ok(())` if the state is valid
/// * `Err` with detailed message if corrupted
pub fn validate_work_dir_state(repo_root: &Path) -> Result<()> {
    let state = check_work_dir_state(repo_root);
    let in_worktree = is_in_worktree(repo_root);

    match (&state, in_worktree) {
        // Main repo with directory - correct
        (WorkDirState::Directory, false) => Ok(()),
        // Main repo with missing state dir - fine, will be created
        (WorkDirState::Missing, false) => Ok(()),
        // Worktree with symlink - correct
        (WorkDirState::Symlink { .. }, true) => Ok(()),
        // Worktree with missing state dir - will be created as symlink
        (WorkDirState::Missing, true) => Ok(()),

        // Main repo with symlink - CORRUPTED!
        (WorkDirState::Symlink { target }, false) => Err(symlink_in_main_repo_error(target)),

        // Worktree with directory instead of symlink - unusual but not fatal
        (WorkDirState::Directory, true) => {
            eprintln!(
                "Warning: {DISPLAY_PATH} is a directory in worktree (expected symlink). \
                 This may cause state inconsistencies."
            );
            Ok(())
        }

        // Invalid state
        (WorkDirState::Invalid, _) => {
            bail!(
                "{DISPLAY_PATH} exists but is neither a directory nor symlink. \
                 Remove it and run 'loom init' again."
            );
        }
    }
}

fn symlink_in_main_repo_error(target: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "\n\
        ============================================================\n\
        CRITICAL: {DISPLAY_PATH} directory is corrupted!\n\
        ============================================================\n\
        \n\
        The {DISPLAY_PATH} directory is a symlink (-> {target}) in the main repo.\n\
        This typically happens when {DISPLAY_PATH} from a worktree was committed.\n\
        \n\
        TO FIX:\n\
        1. Remove the symlink: rm {DISPLAY_PATH}\n\
        2. Run: loom init <your-plan> --clean\n\
        \n\
        Or run: loom repair --fix\n\
        \n\
        PREVENTION: Always use 'git add <specific-files>' instead of\n\
        'git add -A' or 'git add .' in worktrees.\n\
        ============================================================"
    )
}

/// File name probed inside an ignored directory; it need not exist, git
/// applies directory rules to the leading components of the path.
const IGNORE_PROBE: &str = ".ignore-probe";

/// Ask git whether `rel` (relative to `repo_root`) is ignored
///
/// Discovery is capped at `repo_root`'s parent, so git answers only when
/// `repo_root` itself is a git work tree and never borrows the ignore rules
/// of an enclosing repository.
///
/// # Arguments
/// * `repo_root` - Path to the repository root
/// * `rel` - Path relative to `repo_root`
///
/// # Returns
/// `Some(verdict)` when git answered (exit 0 ignored, 1 not ignored), `None`
/// when git could not answer (not a repository, spawn failure, timeout)
fn git_ignores(repo_root: &Path, rel: &str) -> Option<bool> {
    let ceiling = repo_root.parent().map(|p| p.as_os_str());
    let env: Vec<(&str, &std::ffi::OsStr)> = ceiling
        .map(|c| ("GIT_CEILING_DIRECTORIES", c))
        .into_iter()
        .collect();
    let output =
        crate::git::runner::run_git_with_env(&["check-ignore", "-q", "--", rel], &env, repo_root)
            .ok()?;
    match output.status.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

/// Check whether `.gitignore` in `repo_root` has a line equal to one of `names`
///
/// # Arguments
/// * `repo_root` - Path to the repository root
/// * `names` - Accepted literal lines
///
/// # Returns
/// true if a trimmed line matches; false when `.gitignore` is missing or unreadable
fn gitignore_lists(repo_root: &Path, names: &[&str]) -> bool {
    match std::fs::read_to_string(repo_root.join(".gitignore")) {
        Ok(content) => content.lines().any(|line| names.contains(&line.trim())),
        Err(_) => false,
    }
}

/// Check if the state directory is properly ignored by git
///
/// The verdict is git's (`git check-ignore`) when `repo_root` is a git work
/// tree, so any rule git honours counts (a bare `.loom`, a glob). Otherwise
/// the literal `.gitignore` lines `.loom/work/` / `.loom/work` decide.
///
/// # Arguments
/// * `repo_root` - Path to the repository root
///
/// # Returns
/// true if the state directory is ignored
pub fn is_work_dir_git_ignored(repo_root: &Path) -> bool {
    git_ignores(repo_root, &format!(".loom/work/{IGNORE_PROBE}"))
        .unwrap_or_else(|| gitignore_lists(repo_root, &[".loom/work/", ".loom/work"]))
}

/// Check if .worktrees is properly ignored by git
///
/// The verdict is git's (`git check-ignore`) when `repo_root` is a git work
/// tree, otherwise the literal `.worktrees/` / `.worktrees` `.gitignore` lines.
///
/// # Arguments
/// * `repo_root` - Path to the repository root
///
/// # Returns
/// true if .worktrees is ignored
pub fn is_worktrees_git_ignored(repo_root: &Path) -> bool {
    git_ignores(repo_root, &format!(".worktrees/{IGNORE_PROBE}"))
        .unwrap_or_else(|| gitignore_lists(repo_root, &[".worktrees/", ".worktrees"]))
}

#[cfg(test)]
mod tests;
