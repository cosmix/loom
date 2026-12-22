//! Worktree cleanup operations

use anyhow::{Context, Result};
use std::collections::HashSet;
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::{AsRawFd, OwnedFd};
use std::path::Path;

use super::worktree_failure::{recover_half_removed, removal_failure, require_unregistered};
use crate::fs::memory::SPOOL_RELPATH as MEMORY_SPOOL_RELPATH;
use crate::fs::safe_fs::{open_safely, safe_open_dirfd};
use crate::fs::safe_read::{list_dir_no_follow, EntryKind};
use crate::git::runner::run_git_checked;
use crate::git::tool_artifacts::NAMES;
use crate::git::worktree::{is_test_request_name, WorktreeGit, TEST_REQUEST_DIR};
use crate::telemetry::TELEMETRY_SPOOL_RELPATH;

/// Clean up a single worktree for a stage
///
/// # Arguments
/// * `stage_id` - The stage ID whose worktree to remove
/// * `repo_root` - Path to the repository root
/// * `force` - Force removal even with uncommitted changes
///
/// # Returns
/// `true` if the worktree was removed, `false` if it didn't exist
pub fn cleanup_worktree(stage_id: &str, repo_root: &Path, force: bool) -> Result<bool> {
    crate::validation::validate_id(stage_id).context("Invalid stage ID for worktree cleanup")?;
    let worktree_path = repo_root.join(".worktrees").join(stage_id);

    if !worktree_directory_exists(&worktree_path)? {
        if !force {
            require_unregistered(&worktree_path, repo_root)?;
        }
        return Ok(false);
    }
    if !force && worktree_path.join(".git").try_exists()? {
        remove_worktree_scaffold(&worktree_path, repo_root)?;
    }

    let worktree = worktree_path.to_string_lossy().to_string();
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&worktree);

    match run_git_checked(&args, repo_root) {
        Ok(_) => Ok(true),
        Err(e) => {
            if force {
                std::fs::remove_dir_all(&worktree_path).with_context(|| {
                    format!(
                        "Failed to manually remove worktree at {} after git error: {}",
                        worktree_path.display(),
                        e
                    )
                })?;
                Ok(true)
            } else if recover_half_removed(&worktree_path, repo_root, &e)? {
                Ok(true)
            } else {
                Err(removal_failure(&worktree_path, repo_root, e))
            }
        }
    }
}

/// Strictly inspect a worktree path without following a symlink outside the repository.
pub(crate) fn worktree_directory_exists(worktree_path: &Path) -> Result<bool> {
    let metadata = match std::fs::symlink_metadata(worktree_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("Failed to inspect {}", worktree_path.display()))
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        anyhow::bail!(
            "Refusing to treat non-directory path {} as a worktree",
            worktree_path.display()
        );
    }
    Ok(true)
}

/// Repo-relative `.claude`/`CLAUDE.md`/`.loom` and sandbox-stub paths Git
/// tracks in `worktree_path`'s repository.
/// Creation only plants scaffold when the checkout carries none of its own
/// (`setup_claude_directory`, `setup_root_claude_md`), and the spool files
/// (see `remove_drained_spool`) are runtime output creation loom never commits
/// either — so anything git tracks under these paths was never loom's to
/// remove. Failure leaves ownership unknown and must prevent mutation.
pub(super) fn tracked_scaffold_paths(
    worktree_path: &Path,
    repo_root: &Path,
) -> Result<HashSet<String>> {
    let mut args = vec![
        "ls-files",
        "-z",
        "--",
        ".claude",
        "CLAUDE.md",
        ".loom",
        TEST_REQUEST_DIR,
    ];
    args.extend(NAMES);
    WorktreeGit::pinned(repo_root, worktree_path)
        .and_then(|git| git.run_checked(&args))
        .map(|out| {
            out.split('\0')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .context("Failed to determine tracked worktree scaffold paths")
}

/// Remove only Loom-generated scaffold before non-forced Git removal.
///
/// Loom only removes the scaffold it planted. The state-root link is always
/// the symlink `ensure_work_symlink` creates at `.loom/work`, so a non-symlink
/// there is refused as wrong (`remove_required_symlink`); it is a no-op when
/// absent. The `.claude/` and root
/// `CLAUDE.md` halves both mirror creation's "plant only when absent"
/// condition: `.claude/CLAUDE.md` and root `CLAUDE.md` are scaffold only when
/// they are the symlinks `setup_claude_directory` / `setup_root_claude_md`
/// create for repos that carry none of their own. When the repo tracks
/// either path, the worktree checks it out as the repo's own file — not
/// scaffold — and it is left in place for `git worktree remove` (or `git
/// status`) to judge, regardless of whether it happens to be a symlink.
/// Finally, drained memory and telemetry spools are removed the same way:
/// they are loom's own sandboxed-write fallbacks, not agent work,
/// and left on disk it is exactly the kind of untracked file that makes
/// non-forced `git worktree remove` refuse.
pub(crate) fn remove_worktree_scaffold(worktree_path: &Path, repo_root: &Path) -> Result<()> {
    let tracked = tracked_scaffold_paths(worktree_path, repo_root)?;
    remove_worktree_scaffold_known(worktree_path, &tracked)
}

#[cfg(test)]
pub(crate) fn remove_worktree_scaffold_with_known_paths(worktree_path: &Path) -> Result<()> {
    remove_worktree_scaffold_known(worktree_path, &HashSet::new())
}

fn remove_worktree_scaffold_known(worktree_path: &Path, tracked: &HashSet<String>) -> Result<()> {
    let loom = worktree_path.join(".loom");
    // Never traverse a project-provided directory symlink to remove scaffold.
    if !tracked.contains(".loom") && !loom.is_symlink() {
        if !tracks_path(tracked, ".loom/work") {
            remove_required_symlink(&loom.join("work"))?;
        }
        remove_drained_spool(worktree_path, tracked, MEMORY_SPOOL_RELPATH, "memory")?;
        remove_drained_spool(worktree_path, tracked, TELEMETRY_SPOOL_RELPATH, "telemetry")?;
        let _ = std::fs::remove_dir(&loom);
    }
    let claude_dir = worktree_path.join(".claude");
    if claude_dir.is_symlink() {
        if !tracked.contains(".claude") {
            remove_if_symlink(&claude_dir)?;
        }
    } else if claude_dir.exists() {
        remove_known_claude_scaffold(&claude_dir, tracked)?;
    }
    if !tracked.contains("CLAUDE.md") {
        remove_if_symlink(&worktree_path.join("CLAUDE.md"))?;
    }
    remove_test_request_scaffold(worktree_path, tracked)?;
    remove_sandbox_stubs(worktree_path, tracked)
}

/// Remove loom's own entries under `.loom-test/` without following links, then
/// remove the directory if empty. Tracked paths, symlinks at `.loom-test`, and
/// any project files stay intact for git to judge.
fn remove_test_request_scaffold(worktree_path: &Path, tracked: &HashSet<String>) -> Result<()> {
    if tracks_path(tracked, TEST_REQUEST_DIR) {
        return Ok(());
    }
    let root_fd = match safe_open_dirfd(worktree_path) {
        Ok(fd) => fd,
        Err(err) if is_absent_or_non_dir(&err) => return Ok(()),
        Err(err) => return Err(err),
    };
    let flags = libc::O_DIRECTORY | libc::O_RDONLY | libc::O_NONBLOCK;
    let dir_fd = match open_safely(root_fd.as_raw_fd(), Path::new(TEST_REQUEST_DIR), flags, 0) {
        Ok(fd) => fd,
        Err(err) if is_absent_or_non_dir(&err) => return Ok(()),
        Err(err) => return Err(err),
    };
    for (name, kind) in list_dir_no_follow(&dir_fd, Path::new(""))? {
        if kind != EntryKind::Directory && name.to_str().is_some_and(is_test_request_name) {
            unlink_at_ignoring(&dir_fd, name.as_bytes(), 0, &[libc::ENOENT])?;
        }
    }
    drop(dir_fd);
    let ignore = [libc::ENOENT, libc::ENOTEMPTY, libc::EEXIST, libc::ENOTDIR];
    unlink_at_ignoring(
        &root_fd,
        TEST_REQUEST_DIR.as_bytes(),
        libc::AT_REMOVEDIR,
        &ignore,
    )
}

fn is_absent_or_non_dir(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause.downcast_ref::<io::Error>().is_some_and(|e| {
            matches!(
                e.raw_os_error(),
                Some(libc::ENOENT | libc::ELOOP | libc::ENOTDIR)
            )
        })
    })
}

fn unlink_at_ignoring(dir_fd: &OwnedFd, name: &[u8], flags: i32, ignore: &[i32]) -> Result<()> {
    let c_name = CString::new(name).context("test request entry name holds NUL byte")?;
    // SAFETY: `dir_fd` is a valid open directory fd and `c_name` is NUL-terminated.
    if unsafe { libc::unlinkat(dir_fd.as_raw_fd(), c_name.as_ptr(), flags) } < 0 {
        let err = io::Error::last_os_error();
        if !err.raw_os_error().is_some_and(|raw| ignore.contains(&raw)) {
            return Err(err).context("Failed to remove test request scaffold entry");
        }
    }
    Ok(())
}

fn tracks_path(tracked: &HashSet<String>, path: &str) -> bool {
    let prefix = format!("{path}/");
    tracked.contains(path) || tracked.iter().any(|entry| entry.starts_with(&prefix))
}

/// Remove the zero-byte regular files a sandbox leaves at the worktree root
/// under the `git::tool_artifacts::NAMES` names. Tracked names, absent paths, files
/// with content, symlinks, directories and device nodes are left for
/// `git worktree remove` (or `git status`) to judge.
fn remove_sandbox_stubs(worktree_path: &Path, tracked: &HashSet<String>) -> Result<()> {
    for name in NAMES {
        if tracked.contains(name) {
            continue;
        }
        let path = worktree_path.join(name);
        // Unlike is_regular_no_follow, one metadata snapshot must also prove the file is empty.
        if matches!(std::fs::symlink_metadata(&path), Ok(m) if m.is_file() && m.len() == 0) {
            std::fs::remove_file(&path)
                .with_context(|| format!("Failed to remove sandbox stub {}", path.display()))?;
        }
    }
    Ok(())
}

/// Remove a drained Loom spool, then remove `.loom/` if that leaves it empty.
///
/// Sandboxed stage writes that cannot reach the state-root symlink fall back
/// to files under `.loom/`. Draining empties a spool but never deletes it, so
/// it remains an untracked path that makes non-forced `git worktree remove`
/// refuse. Removal here is conservative in the same way the rest of this
/// module is: skipped when git tracks the spool path (`tracked`, see
/// `tracked_scaffold_paths` — an unusual repo could commit it), and the file
/// is only ever removed when it is an empty REGULAR file, never a symlink — a
/// symlink at that path is left for `git worktree remove` (or `git status`)
/// to judge rather than followed and destroyed. The `.loom/` directory is
/// removed only once removing the spool leaves it empty, mirroring
/// `remove_known_claude_scaffold`'s "directory removed only once empty"
/// rule — a `.loom/` holding a user's `config.toml` or anything else must
/// survive.
fn remove_drained_spool(
    worktree_path: &Path,
    tracked: &HashSet<String>,
    spool_relpath: &str,
    spool_kind: &str,
) -> Result<()> {
    if tracked.contains(spool_relpath) {
        return Ok(());
    }
    let spool_path = worktree_path.join(spool_relpath);
    // Unlike is_regular_no_follow, one metadata snapshot must also prove the spool is empty.
    match std::fs::symlink_metadata(&spool_path) {
        Ok(metadata) if metadata.is_file() => {
            anyhow::ensure!(
                metadata.len() == 0,
                "Refusing to remove undrained {spool_kind} spool {}",
                spool_path.display()
            );
            std::fs::remove_file(&spool_path).with_context(|| {
                format!(
                    "Failed to remove drained {spool_kind} spool {}",
                    spool_path.display()
                )
            })?;
        }
        // Absent, a symlink, or (unexpectedly) a directory — none of those
        // are loom's drained spool to remove.
        _ => return Ok(()),
    }

    if let Some(loom_dir) = spool_path.parent() {
        remove_if_empty_dir(loom_dir)?;
    }
    Ok(())
}

/// Remove `dir` only if it exists and is empty. A directory that still holds
/// entries — or is already gone — is left exactly as it is.
fn remove_if_empty_dir(dir: &Path) -> Result<()> {
    let is_empty = match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error).with_context(|| format!("Failed to inspect {}", dir.display()))
        }
    };
    if is_empty {
        std::fs::remove_dir(dir)
            .with_context(|| format!("Failed to remove empty directory {}", dir.display()))?;
    }
    Ok(())
}

/// Remove generated `.claude/` scaffold entries, skipping anything Loom did
/// not create.
///
/// Only `CLAUDE.md` (the generated symlink) and `settings.json` /
/// `settings.local.json` (loom-generated files) are ever candidates for
/// removal, and only when `tracked` (see `tracked_scaffold_paths`) does not
/// already track them under the repo — a tracked entry is the repo's own,
/// not scaffold. Any other entry — a `.cc-writes/` runtime directory Claude
/// Code creates, user notes — is left untouched. The directory itself is
/// removed only once it is empty; a non-empty `.claude/` is left for `git
/// worktree remove` (or `git status`) to judge.
fn remove_known_claude_scaffold(claude_dir: &Path, tracked: &HashSet<String>) -> Result<()> {
    for entry in std::fs::read_dir(claude_dir)
        .with_context(|| format!("Failed to inspect {}", claude_dir.display()))?
    {
        let entry = entry.context("Failed to inspect .claude scaffold entry")?;
        let path = entry.path();
        if let Some(name) = entry.file_name().to_str() {
            remove_claude_entry(&path, name, tracked)?;
        }
    }

    let is_empty = std::fs::read_dir(claude_dir)
        .with_context(|| format!("Failed to inspect {}", claude_dir.display()))?
        .next()
        .is_none();
    if is_empty {
        std::fs::remove_dir(claude_dir).with_context(|| {
            format!(
                "Failed to remove scaffold directory {}",
                claude_dir.display()
            )
        })?;
    }
    Ok(())
}

/// Remove a single `.claude/` entry if it is generated scaffold; otherwise
/// leave it in place untouched.
fn remove_claude_entry(path: &Path, name: &str, tracked: &HashSet<String>) -> Result<()> {
    if tracked.contains(&format!(".claude/{name}")) {
        return Ok(());
    }
    match name {
        "CLAUDE.md" => remove_if_symlink(path),
        "settings.json" | "settings.local.json" => {
            if path.is_dir() && !path.is_symlink() {
                // Unexpected directory where a generated file belongs; leave
                // it for git to judge rather than destroying it.
                return Ok(());
            }
            std::fs::remove_file(path)
                .with_context(|| format!("Failed to remove generated scaffold {}", path.display()))
        }
        _ => Ok(()),
    }
}

fn remove_required_symlink(path: &Path) -> Result<()> {
    if path.exists() && !path.is_symlink() {
        anyhow::bail!(
            "Refusing to remove non-symlink worktree scaffold at {}",
            path.display()
        );
    }
    remove_if_symlink(path)
}

fn remove_if_symlink(path: &Path) -> Result<()> {
    if path.is_symlink() {
        std::fs::remove_file(path)
            .with_context(|| format!("Failed to remove symlink at {}", path.display()))?;
    }
    Ok(())
}
