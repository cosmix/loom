use super::{
    append, open_dir_safely, open_safely, path_to_cstring, validate_relpath, MAX_LOG_BYTES,
};
use crate::fs::{safe_read, safe_replace};
use anyhow::{bail, Context, Result};
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};

mod tree;
pub use tree::{safe_remove_empty_dir_in_workdir, safe_remove_tree_in_workdir};

/// Write `content` to `relpath` under `dirfd` with an exclusive flock,
/// refusing every symlink along the path. This in-place writer locks the opened
/// data inode before truncation; it does not provide the crash-atomic
/// replacement semantics of `locking::locked_write`.
pub fn safe_locked_write_in_workdir(dirfd: RawFd, relpath: &Path, content: &[u8]) -> Result<()> {
    write_locked_in_place(dirfd, relpath, content, 0o600, None)
}

/// Append the complete buffer while holding an exclusive flock; cooperating
/// appenders cannot interleave its partial writes.
pub fn safe_append_in_workdir(dirfd: RawFd, relpath: &Path, content: &[u8]) -> Result<()> {
    let content = enforce_size_limit(content)?;
    write_all_at(&append::open_append_at(dirfd, relpath)?, content, relpath)
}

/// Create `relpath` under `dirfd` with `O_EXCL`: fails if the file already
/// exists. Used for handoffs and other artefacts that must be unique.
pub fn safe_create_new_in_workdir(dirfd: RawFd, relpath: &Path, content: &[u8]) -> Result<()> {
    let content = enforce_size_limit(content)?;
    let fd = open_safely(
        dirfd,
        relpath,
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
        0o600,
    )?;
    write_all_at(&fd, content, relpath)?;
    Ok(())
}

/// `mkdirat` for the final component of `relpath` with `O_EXCL` semantics:
/// fails with `EEXIST` if the directory already exists. Intermediate
/// components are walked with `O_NOFOLLOW | O_DIRECTORY` (no auto-create),
/// so an attacker cannot redirect creation through a planted symlink.
pub fn safe_create_new_dir_in_workdir(
    dirfd: RawFd,
    relpath: &Path,
    mode: libc::mode_t,
) -> Result<()> {
    let components = validate_relpath(relpath)?;
    let parent_fd = parent_dirfd_for(dirfd, &components)?;
    let final_name = components.last().unwrap();
    let c = path_to_cstring(final_name)?;
    // SAFETY: parent_fd is valid; c is NUL-terminated.
    let r = unsafe { libc::mkdirat(parent_fd.as_raw_fd(), c.as_ptr(), mode) };
    if r < 0 {
        return Err(io::Error::last_os_error())
            .with_context(|| format!("safe_fs: mkdirat failed on {}", relpath.display()));
    }
    Ok(())
}

/// `renameat` under `dirfd`. Both `from` and `to` are validated relpaths;
/// each is anchored at the parent's dirfd resolved via `O_NOFOLLOW`-walked
/// `open_dir_safely`, so neither the source nor the destination component
/// may pass through a symlink.
pub fn safe_rename_in_workdir(dirfd: RawFd, from: &Path, to: &Path) -> Result<()> {
    let from_components = validate_relpath(from)?;
    let to_components = validate_relpath(to)?;

    let from_parent_fd = parent_dirfd_for(dirfd, &from_components)?;
    let to_parent_fd = parent_dirfd_for(dirfd, &to_components)?;

    let from_name = path_to_cstring(from_components.last().unwrap())?;
    let to_name = path_to_cstring(to_components.last().unwrap())?;

    // SAFETY: fds are valid; both names are NUL-terminated.
    let r = unsafe {
        libc::renameat(
            from_parent_fd.as_raw_fd(),
            from_name.as_ptr(),
            to_parent_fd.as_raw_fd(),
            to_name.as_ptr(),
        )
    };
    if r < 0 {
        return Err(io::Error::last_os_error()).with_context(|| {
            format!(
                "safe_fs: renameat failed: {} -> {}",
                from.display(),
                to.display()
            )
        });
    }
    Ok(())
}

fn components_path(components: &[Vec<u8>]) -> PathBuf {
    let mut path = PathBuf::new();
    for component in components {
        path.push(OsStr::from_bytes(component));
    }
    path
}

fn parent_dirfd_for(dirfd: RawFd, components: &[Vec<u8>]) -> Result<OwnedFd> {
    if components.len() == 1 {
        // SAFETY: dup duplicates a valid fd, returning a fresh owned fd.
        let dup = unsafe { libc::dup(dirfd) };
        if dup < 0 {
            return Err(io::Error::last_os_error()).context("safe_fs: dup dirfd failed");
        }
        // SAFETY: successful `dup` returned a fresh descriptor whose ownership
        // is transferred exactly once to `OwnedFd`.
        return Ok(unsafe { OwnedFd::from_raw_fd(dup) });
    }
    let parent_components = &components[..components.len() - 1];
    open_dir_safely(dirfd, &components_path(parent_components))
}

/// Atomically replace a file beneath `project_root` through an anchored parent.
/// Intermediate symlinks are refused and the replacement uses private mode.
pub fn safe_replace_outside_workdir(
    target: &Path,
    project_root: &Path,
    content: &[u8],
) -> Result<()> {
    let content = enforce_size_limit(content)?;
    let (root, relative) = safe_replace::split_under_root(target, project_root)?;
    safe_replace::replace_private(&root, relative, content)
}

/// Like `safe_locked_write_in_workdir` but sets the file mode via `fchmod`
/// after open. Used for wrapper scripts that must be executable (0o755).
pub fn safe_write_with_mode_in_workdir(
    dirfd: RawFd,
    relpath: &Path,
    content: &[u8],
    mode: libc::mode_t,
) -> Result<()> {
    write_locked_in_place(dirfd, relpath, content, mode, Some(mode))
}

fn write_locked_in_place(
    dirfd: RawFd,
    relpath: &Path,
    content: &[u8],
    create_mode: libc::mode_t,
    forced_mode: Option<libc::mode_t>,
) -> Result<()> {
    let content = enforce_size_limit(content)?;
    #[allow(clippy::useless_conversion)] // mode_t is u32 on Linux but u16 on macOS
    let create_mode: u32 = create_mode.into();
    let fd = open_locked_regular(dirfd, relpath, libc::O_WRONLY | libc::O_CREAT, create_mode)?;
    // Truncate after locking so another writer cannot truncate during our write.
    // SAFETY: `fd` is a live, exclusively locked descriptor opened for writing.
    if unsafe { libc::ftruncate(fd.as_raw_fd(), 0) } < 0 {
        return Err(io::Error::last_os_error())
            .with_context(|| format!("safe_fs: ftruncate failed on {}", relpath.display()));
    }
    write_all_at(&fd, content, relpath)?;
    if let Some(mode) = forced_mode {
        // Force the requested mode regardless of umask.
        // SAFETY: `fd` is live and `mode` is a platform `mode_t` supplied by the caller.
        if unsafe { libc::fchmod(fd.as_raw_fd(), mode) } < 0 {
            return Err(io::Error::last_os_error())
                .with_context(|| format!("safe_fs: fchmod failed on {}", relpath.display()));
        }
    }
    // SAFETY: `fd` remains live and owned for the duration of the call.
    if unsafe { libc::fsync(fd.as_raw_fd()) } < 0 {
        return Err(io::Error::last_os_error())
            .with_context(|| format!("safe_fs: fsync failed on {}", relpath.display()));
    }
    Ok(())
}

/// Remove `relpath` under `dirfd` via `unlinkat`. Refuses paths with `..`
/// components and absolute prefixes.
pub fn safe_remove_in_workdir(dirfd: RawFd, relpath: &Path) -> Result<()> {
    let components = validate_relpath(relpath)?;
    let parent = components_path(&components[..components.len() - 1]);
    let final_name = components.last().unwrap();
    let parent_fd = if parent.as_os_str().is_empty() {
        // SAFETY: dup duplicates a valid fd, returning a fresh owned fd.
        let dup = unsafe { libc::dup(dirfd) };
        if dup < 0 {
            return Err(io::Error::last_os_error()).context("safe_fs: dup dirfd failed");
        }
        // SAFETY: successful `dup` returned a fresh descriptor whose ownership
        // is transferred exactly once to `OwnedFd`.
        unsafe { OwnedFd::from_raw_fd(dup) }
    } else {
        open_dir_safely(dirfd, &parent)?
    };
    let c = path_to_cstring(final_name)?;
    // SAFETY: parent_fd is valid; c is NUL-terminated.
    if unsafe { libc::unlinkat(parent_fd.as_raw_fd(), c.as_ptr(), 0) } < 0 {
        let err = io::Error::last_os_error();
        let raw = err.raw_os_error().unwrap_or(0);
        if raw == libc::ENOENT {
            return Ok(());
        }
        return Err(err)
            .with_context(|| format!("safe_fs: unlinkat failed on {}", relpath.display()));
    }
    Ok(())
}

pub(super) fn open_locked_regular(
    dirfd: RawFd,
    path: &Path,
    flags: i32,
    mode: u32,
) -> Result<OwnedFd> {
    let fd = open_safely(dirfd, path, flags | libc::O_NONBLOCK, mode)?;
    let file = std::fs::File::from(fd);
    safe_read::single_link_regular_file(&file)?;
    let fd = OwnedFd::from(file);
    flock_exclusive(&fd)?;
    let file = std::fs::File::from(fd);
    safe_read::single_link_regular_file(&file)?;
    Ok(OwnedFd::from(file))
}

pub(crate) fn flock_exclusive(fd: &OwnedFd) -> Result<()> {
    // SAFETY: fd is valid; LOCK_EX is a constant.
    if unsafe { libc::flock(fd.as_raw_fd(), libc::LOCK_EX) } < 0 {
        return Err(io::Error::last_os_error()).context("safe_fs: flock LOCK_EX failed");
    }
    Ok(())
}

fn write_all_at(fd: &OwnedFd, mut buf: &[u8], relpath: &Path) -> Result<()> {
    while !buf.is_empty() {
        // SAFETY: fd is valid; buf has the documented length.
        let n = unsafe { libc::write(fd.as_raw_fd(), buf.as_ptr() as *const _, buf.len()) };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(err)
                .with_context(|| format!("safe_fs: write failed on {}", relpath.display()));
        }
        if n == 0 {
            bail!("safe_fs: write returned 0 on {}", relpath.display());
        }
        buf = &buf[n as usize..];
    }
    Ok(())
}

fn enforce_size_limit(content: &[u8]) -> Result<&[u8]> {
    if content.len() > MAX_LOG_BYTES {
        bail!(
            "safe_fs: refusing write of {} bytes (limit {} bytes)",
            content.len(),
            MAX_LOG_BYTES
        );
    }
    Ok(content)
}

#[cfg(all(test, not(target_os = "macos")))]
mod non_utf8_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::safe_fs::safe_open_dirfd;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn locked_write_preserves_the_mode_of_an_existing_file() {
        let temp = tempfile::tempdir().unwrap();
        let dir = safe_open_dirfd(temp.path()).unwrap();
        let relative = Path::new("file");
        let path = temp.path().join(relative);
        std::fs::write(&path, b"old content").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();

        safe_locked_write_in_workdir(dir.as_raw_fd(), relative, b"new").unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        let permissions = std::fs::metadata(&path).unwrap().permissions();
        assert_eq!(permissions.mode() & 0o777, 0o640);
    }
}
