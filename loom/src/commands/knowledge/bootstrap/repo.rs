//! The repository-level preconditions of `loom knowledge bootstrap`: the
//! operator-only guard, the repository root, the `.loom/` ignore file and the
//! run lock.

use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::git::revision::{has_commits, toplevel};
use crate::git::runner::{run_git_bool, run_git_checked};
use crate::git::worktree::WorktreeGit;

/// Bootstrap's scratch directory: the run lock, the brief and the marker.
pub(super) const BOOTSTRAP_DIR: &str = ".loom/work/bootstrap";

const STAGE_REFUSAL: &str = "loom knowledge bootstrap is an operator command; inside a stage use \
     loom knowledge update (unset LOOM_STAGE_ID if this shell is not a stage session)";

/// Refuse to run inside a stage session, via the same check
/// `commands::hook::target::non_empty_env` uses.
pub(super) fn guard_not_in_stage() -> Result<()> {
    if crate::commands::hook::target::non_empty_env("LOOM_STAGE_ID").is_some() {
        bail!(STAGE_REFUSAL);
    }
    Ok(())
}

/// `git rev-parse --show-toplevel` from the cwd, with no cwd fallback, and a
/// `HEAD` the source graph can enumerate.
pub(super) fn resolve_repo_root() -> Result<PathBuf> {
    let root = toplevel(Path::new("."))
        .context("loom knowledge bootstrap must run inside a git repository")?;
    if !has_commits(&WorktreeGit::discovered(&root))? {
        bail!("loom knowledge bootstrap needs at least one commit");
    }
    Ok(root)
}

/// Write `.loom/.gitignore` (`*`) when nothing under `.loom/` is tracked, the
/// file does not exist, and the repository does not already ignore both
/// `.loom/cache` and `.loom/work`. Never touches the repository's own
/// `.gitignore`. Refuses outright when `.loom` itself is a symlink, since
/// every write this command makes under `.loom/` (this file, the run lock,
/// the brief) would otherwise go through it.
pub(super) fn ensure_loom_ignored(repo_root: &Path) -> Result<()> {
    let loom_dir = repo_root.join(".loom");
    if std::fs::symlink_metadata(&loom_dir).is_ok_and(|meta| meta.file_type().is_symlink()) {
        bail!(
            "refusing to run: {} is a symlink; loom keeps its local state there and will not \
             write through it",
            loom_dir.display()
        );
    }
    let ignore_file = loom_dir.join(".gitignore");
    let tracked = run_git_checked(&["ls-files", "-z", ".loom"], repo_root)?;
    // symlink_metadata: a dangling symlink counts as present, never written through.
    if !tracked.is_empty() || std::fs::symlink_metadata(&ignore_file).is_ok() {
        return Ok(());
    }
    let ignored = |path: &str| run_git_bool(&["check-ignore", "-q", path], repo_root);
    if ignored(".loom/cache") && ignored(".loom/work") {
        return Ok(());
    }
    std::fs::create_dir_all(&loom_dir).context("failed to create .loom/")?;
    std::fs::write(&ignore_file, "*\n")
        .with_context(|| format!("failed to write {}", ignore_file.display()))?;
    println!("wrote .loom/.gitignore so loom's cache and scratch files stay out of git");
    Ok(())
}

/// Take the non-blocking run lock `.loom/work/bootstrap/.lock`; the returned
/// `File` holds it until dropped.
pub(super) fn acquire_run_lock(repo_root: &Path) -> Result<File> {
    let dir = repo_root.join(BOOTSTRAP_DIR);
    std::fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let path = dir.join(".lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .with_context(|| format!("failed to open run lock {}", path.display()))?;
    match fs2::FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(file),
        Err(error) if error.kind() == ErrorKind::WouldBlock => bail!(
            "another loom knowledge bootstrap is already running in {}",
            repo_root.display()
        ),
        Err(error) => {
            Err(error).with_context(|| format!("failed to lock run lock {}", path.display()))
        }
    }
}
