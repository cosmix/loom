//! Request creation, worktree discovery, and pending-marker resume for `loom test`.

use std::ffi::OsStr;
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use chrono::{DateTime, Utc};
use nix::fcntl::AtFlags;
use nix::sys::stat::{fstatat, utimensat, UtimensatFlags};
use nix::sys::time::TimeSpec;
use serde::{Deserialize, Serialize};

use crate::fs::safe_fs::{
    open_safely, safe_create_dir_all, safe_open_dirfd, safe_remove_in_workdir,
    safe_rename_in_workdir,
};
use crate::fs::safe_read::{
    is_not_found, kind_of_mode, read_open_bounded, single_link_regular_file, EntryKind,
};
use crate::git::worktree::{WorktreeGit, TEST_REQUEST_DIR};
use crate::host_verify::test_jobs::wire::{self, RequestFile};
use crate::relay::new_request_id;
use crate::validation::lower_hex;

const MARKER_MAX_BYTES: usize = 4 * 1024;
const REQUEST_DIR_MODE: libc::mode_t = 0o700;
const REQUEST_FILE_MODE: u32 = 0o600;

/// Marker left by a call that returned `Pending`, so the next identical command
/// resumes waiting on the same job id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PendingMarker {
    pub(crate) id: String,
    pub(crate) requested_at: DateTime<Utc>,
}

/// Find the stage worktree root containing `cwd`: the first ancestor `A` whose
/// parent directory is named `.worktrees` and where `A/.git` is a regular file.
pub(crate) fn worktree_root(cwd: &Path) -> Result<PathBuf> {
    let canon = cwd
        .canonicalize()
        .with_context(|| format!("cannot resolve working directory {}", cwd.display()))?;
    for ancestor in canon.ancestors() {
        let under_worktrees = ancestor
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == OsStr::new(".worktrees"));
        let linked_git = std::fs::symlink_metadata(ancestor.join(".git"))
            .is_ok_and(|meta| meta.file_type().is_file());
        if under_worktrees && linked_git {
            return Ok(ancestor.to_path_buf());
        }
    }
    bail!("loom test runs inside a stage worktree (.worktrees/<stage>/)")
}

/// Working directory relative to the canonical worktree `root` (empty at root).
pub(crate) fn relative_dir(root: &Path, cwd: &Path) -> Result<String> {
    let canon = cwd
        .canonicalize()
        .with_context(|| format!("cannot resolve working directory {}", cwd.display()))?;
    let rel = canon.strip_prefix(root).with_context(|| {
        format!(
            "{} is not inside worktree {}",
            canon.display(),
            root.display()
        )
    })?;
    rel.to_str()
        .map(str::to_string)
        .context("working directory path is not valid UTF-8")
}

/// Refuse when `git ls-files` in `root` shows tracked paths under `.loom-test/`.
/// If git cannot answer here, do not refuse (the daemon checks again).
fn check_not_tracked(root: &Path) -> Result<()> {
    if let Ok(listed) =
        WorktreeGit::discovered(root).run_checked(&["ls-files", "-z", "--", TEST_REQUEST_DIR])
    {
        if !listed.is_empty() {
            bail!(
                "this project tracks {TEST_REQUEST_DIR}/, which loom test needs; \
                 it cannot run here"
            );
        }
    }
    Ok(())
}

/// Open `<root>/.loom-test` as a dirfd without following symlinks.
pub(crate) fn open_request_dir_fd(root: &Path) -> Result<OwnedFd> {
    let root_fd = safe_open_dirfd(root)?;
    let flags = libc::O_DIRECTORY | libc::O_RDONLY | libc::O_NONBLOCK;
    open_safely(root_fd.as_raw_fd(), Path::new(TEST_REQUEST_DIR), flags, 0)
        .with_context(|| format!("cannot open {TEST_REQUEST_DIR} in {}", root.display()))
}

/// Validate and atomically write a new request file under `<root>/.loom-test/`.
/// Writes no pending marker.
pub(crate) fn write_request(root: &Path, file: &RequestFile) -> Result<String> {
    wire::check_request(file).map_err(|reason| anyhow::anyhow!("{reason}"))?;
    check_not_tracked(root)?;
    safe_create_dir_all(root, Path::new(TEST_REQUEST_DIR), REQUEST_DIR_MODE)
        .with_context(|| format!("cannot prepare {TEST_REQUEST_DIR} in {}", root.display()))?;
    let dir_fd = open_request_dir_fd(root)?;
    let bytes = serde_json::to_vec(file).context("cannot encode test request")?;
    ensure!(
        bytes.len() <= wire::MAX_REQUEST_BYTES,
        "test request exceeds {} bytes",
        wire::MAX_REQUEST_BYTES
    );
    let id = new_request_id();
    let tmp_name = format!(".{id}.tmp");
    write_atomic_in_dir(&dir_fd, &tmp_name, &wire::request_name(&id), &bytes)?;
    Ok(id)
}

/// Atomically take the pending marker for `digest` by renaming it to a unique
/// temp name, reading it safely, and unlinking it. Returns `Some(marker)` only
/// when a request, claim, or result file for `marker.id` is still present.
pub(crate) fn take_pending_marker(root: &Path, digest: &str) -> Result<Option<PendingMarker>> {
    if !lower_hex(digest, &[32]) {
        return Ok(None);
    }
    let dir_fd = match open_request_dir_fd(root) {
        Ok(fd) => fd,
        Err(err) if is_not_found(&err) => return Ok(None),
        Err(err) => return Err(err),
    };
    let marker_name = wire::pending_name(digest);
    let Some(claimed_tmp) = claim_marker(&dir_fd, &marker_name) else {
        return Ok(None);
    };
    let bytes = read_regular_single_link(&dir_fd, &claimed_tmp, MARKER_MAX_BYTES)
        .ok()
        .flatten();
    let _ = safe_remove_in_workdir(dir_fd.as_raw_fd(), Path::new(&claimed_tmp));
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let Ok(marker) = serde_json::from_slice::<PendingMarker>(&bytes) else {
        return Ok(None);
    };
    if !lower_hex(&marker.id, &[32]) || !job_has_live_file(&dir_fd, &marker.id) {
        return Ok(None);
    }
    Ok(Some(marker))
}

/// Rename `marker_name` to a temporary name only this caller holds; `None`
/// when there is no marker to take. The mtime is set to now first: the rename
/// keeps it, and the daemon removes an aged temporary name, which between this
/// rename and the read would start a second job.
pub(super) fn claim_marker(dir_fd: &OwnedFd, marker_name: &str) -> Option<String> {
    let claimed_tmp = format!(".{}.tmp", new_request_id());
    // A failure here is an absent marker, which the rename reports.
    let _ = utimensat(
        dir_fd,
        Path::new(marker_name),
        &TimeSpec::UTIME_NOW,
        &TimeSpec::UTIME_NOW,
        UtimensatFlags::NoFollowSymlink,
    );
    safe_rename_in_workdir(
        dir_fd.as_raw_fd(),
        Path::new(marker_name),
        Path::new(&claimed_tmp),
    )
    .ok()
    .map(|()| claimed_tmp)
}

/// Write `marker` to `<digest>.pending` unless a marker with a later
/// `requested_at` already stands there.
pub(crate) fn write_pending_marker(
    root: &Path,
    digest: &str,
    marker: &PendingMarker,
) -> Result<()> {
    ensure!(lower_hex(digest, &[32]), "invalid command digest");
    let dir_fd = open_request_dir_fd(root)?;
    let marker_name = wire::pending_name(digest);
    if let Ok(Some(bytes)) = read_regular_single_link(&dir_fd, &marker_name, MARKER_MAX_BYTES) {
        if let Ok(existing) = serde_json::from_slice::<PendingMarker>(&bytes) {
            if existing.requested_at > marker.requested_at {
                return Ok(());
            }
        }
    }
    let bytes = serde_json::to_vec(marker).context("cannot encode pending marker")?;
    let tmp_name = format!(".{}.tmp", new_request_id());
    write_atomic_in_dir(&dir_fd, &tmp_name, &marker_name, &bytes)
}

/// Remove the result and claim note for `id` after a final answer is printed.
/// Keeps the log copy (pruned by the daemon).
pub(crate) fn cleanup_answered(root: &Path, id: &str) {
    if !lower_hex(id, &[32]) {
        return;
    }
    let Ok(dir_fd) = open_request_dir_fd(root) else {
        return;
    };
    let _ = safe_remove_in_workdir(dir_fd.as_raw_fd(), Path::new(&wire::result_name(id)));
    let _ = safe_remove_in_workdir(dir_fd.as_raw_fd(), Path::new(&wire::claimed_name(id)));
}

/// Read a regular, single-link file inside `dir_fd` without following symlinks,
/// bounded to `max_bytes`. Returns `Ok(None)` when absent.
pub(crate) fn read_regular_single_link(
    dir_fd: &OwnedFd,
    name: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>> {
    let flags = libc::O_RDONLY | libc::O_NONBLOCK;
    let fd = match open_safely(dir_fd.as_raw_fd(), Path::new(name), flags, 0) {
        Ok(fd) => fd,
        Err(err) if is_not_found(&err) => return Ok(None),
        Err(err) => return Err(err),
    };
    let file = File::from(fd);
    single_link_regular_file(&file)?;
    Ok(Some(read_open_bounded(file, Path::new(name), max_bytes)?))
}

/// Whether `name` in `dir_fd` is a regular file with a single link (no follow).
pub(crate) fn is_regular_single_link(dir_fd: &OwnedFd, name: &str) -> bool {
    fstatat(dir_fd, name, AtFlags::AT_SYMLINK_NOFOLLOW)
        .is_ok_and(|stat| kind_of_mode(stat.st_mode) == EntryKind::File && stat.st_nlink == 1)
}

fn job_has_live_file(dir_fd: &OwnedFd, id: &str) -> bool {
    is_regular_single_link(dir_fd, &wire::request_name(id))
        || is_regular_single_link(dir_fd, &wire::claimed_name(id))
        || is_regular_single_link(dir_fd, &wire::result_name(id))
}

fn write_atomic_in_dir(
    dir_fd: &OwnedFd,
    tmp_name: &str,
    final_name: &str,
    bytes: &[u8],
) -> Result<()> {
    let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL;
    let fd = open_safely(
        dir_fd.as_raw_fd(),
        Path::new(tmp_name),
        flags,
        REQUEST_FILE_MODE,
    )
    .with_context(|| format!("cannot create temporary file {tmp_name}"))?;
    let write_res = (|| -> Result<()> {
        let mut file = File::from(fd);
        file.write_all(bytes)
            .with_context(|| format!("cannot write {tmp_name}"))?;
        file.set_permissions(Permissions::from_mode(REQUEST_FILE_MODE))
            .with_context(|| format!("cannot set mode on {tmp_name}"))?;
        file.sync_all()
            .with_context(|| format!("cannot sync {tmp_name}"))?;
        drop(file);
        safe_rename_in_workdir(
            dir_fd.as_raw_fd(),
            Path::new(tmp_name),
            Path::new(final_name),
        )
        .with_context(|| format!("cannot rename {tmp_name} to {final_name}"))
    })();
    if write_res.is_err() {
        let _ = safe_remove_in_workdir(dir_fd.as_raw_fd(), Path::new(tmp_name));
    }
    write_res
}
