//! No-follow filesystem steps for the private trees loom keeps for a boundary:
//! the macOS invocation root (`private_root`) and the agy login and run homes
//! (`crate::agy::home`). Every ancestor of a walked directory is checked by
//! `lstat`: a real directory owned by root or this user and not writable by
//! others unless sticky. Only the walked directory itself is opened
//! (`O_NOFOLLOW`, then matched by device and inode against the check),
//! because a sandbox may grant only metadata on the ancestors. Below it every
//! step is an `openat` or `mkdirat` that never follows a link, so a link
//! planted in the tree cannot redirect creation or copying into another
//! directory.
//!
//! Accepted risk: an ancestor owned by root or this user could be renamed or
//! replaced between its check and the open of the walked directory. Only root
//! or this user can do that, and both already control everything below it.
//! Revisit if a private tree is ever placed under a directory a third party
//! owns.
use std::io::{Read, Write};
use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use nix::errno::Errno;
use nix::fcntl::{openat, OFlag};
use nix::sys::stat::{fchmod, fstat, lstat, mkdirat, Mode, SFlag};

use crate::fs::no_follow_tree::kind;

/// Opens the absolute, normalized directory `path` after proving every
/// prefix of it, `/` included, a trusted directory by `lstat` alone (see
/// `trusted_directory`): ancestors above a private tree are often readable
/// only as metadata under a sandbox, so only `path` itself is opened, with
/// `O_NOFOLLOW`, and the opened directory must be the one last checked.
pub(crate) fn walk(path: &Path) -> std::io::Result<OwnedFd> {
    let invalid = || {
        let detail = format!("{} is not an absolute normalized path", path.display());
        std::io::Error::new(std::io::ErrorKind::InvalidInput, detail)
    };
    let mut components = path.components();
    if components.next() != Some(Component::RootDir) {
        return Err(invalid());
    }
    let mut prefix = PathBuf::from("/");
    let mut checked = trusted_directory(&prefix)?;
    for component in components {
        let Component::Normal(name) = component else {
            return Err(invalid());
        };
        prefix.push(name);
        checked = trusted_directory(&prefix)?;
    }
    let flags = OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    let directory = nix::fcntl::open(path, flags, Mode::empty())?;
    let opened = fstat(&directory)?;
    if (opened.st_dev, opened.st_ino) != (checked.st_dev, checked.st_ino) {
        let detail = format!("{} changed while it was opened", path.display());
        return Err(std::io::Error::other(detail));
    }
    Ok(directory)
}

/// [`walk`], creating a missing leaf of `path` (0700) under its walked
/// parent first; a leaf another process created meanwhile is accepted. An
/// existing directory is opened as it is and never chmodded: an operator's
/// `~/.loom` or `LOOM_HOME` keeps its mode. The parent must exist.
pub(crate) fn walk_or_create(path: &Path) -> Result<OwnedFd> {
    match walk(path) {
        Ok(directory) => return Ok(directory),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| format!("open {}", path.display())),
    }
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        bail!("{} has no parent directory to create it in", path.display());
    };
    let parent_fd = walk(parent).with_context(|| format!("open {}", parent.display()))?;
    match mkdirat(&parent_fd, name, Mode::S_IRWXU) {
        Ok(()) | Err(Errno::EEXIST) => {}
        Err(error) => return Err(error).with_context(|| format!("create {}", path.display())),
    }
    walk(path).with_context(|| format!("open {}", path.display()))
}

/// `lstat`s `path` and requires a real directory (never a symlink) owned by
/// root or this user that no other user can rename entries in: neither group
/// nor world writable unless sticky.
fn trusted_directory(path: &Path) -> std::io::Result<libc::stat> {
    let status = lstat(path)?;
    let refused = |why: &str| {
        let detail = format!("{} {why}", path.display());
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, detail)
    };
    match kind(status.st_mode) {
        SFlag::S_IFDIR => {}
        SFlag::S_IFLNK => return Err(refused("is a symlink; the walk never follows one")),
        _ => return Err(refused("is not a directory")),
    }
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let user = unsafe { libc::geteuid() };
    if status.st_uid != 0 && status.st_uid != user {
        return Err(refused("is owned by another user"));
    }
    let sticky = status.st_mode & libc::S_ISVTX != 0;
    if status.st_mode & 0o022 != 0 && !sticky {
        return Err(refused("is writable by other users"));
    }
    Ok(status)
}

/// Creates `name` under `parent` (0700) and opens it without following a
/// link, requiring this user to own it and closing it to others. With
/// `exclusive`, an existing entry is refused.
pub(crate) fn owned_dir(parent: BorrowedFd<'_>, name: &str, exclusive: bool) -> Result<OwnedFd> {
    match mkdirat(parent, name, Mode::S_IRWXU) {
        Ok(()) => {}
        Err(Errno::EEXIST) if !exclusive => {}
        Err(Errno::EEXIST) => bail!("{name} already exists"),
        Err(error) => return Err(error).with_context(|| format!("create {name}")),
    }
    let flags = OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    let directory = openat(parent, name, flags, Mode::empty())
        .with_context(|| format!("{name} must be a directory, not a symlink"))?;
    let status = fstat(&directory)?;
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let user = unsafe { libc::geteuid() };
    anyhow::ensure!(status.st_uid == user, "{name} is not owned by this user");
    if status.st_mode & 0o777 != 0o700 {
        fchmod(&directory, Mode::S_IRWXU).with_context(|| format!("close {name}"))?;
    }
    Ok(directory)
}

/// The flags a private copy's source is opened with: never through a link,
/// and never blocking on a FIFO planted in its place.
const SOURCE_FLAGS: OFlag = OFlag::O_RDONLY
    .union(OFlag::O_NOFOLLOW)
    .union(OFlag::O_NONBLOCK)
    .union(OFlag::O_CLOEXEC);

/// Copies the regular file `name` of `source_dir`, when present, into
/// `target` as a new 0600 file. A symlink or a non-regular entry is refused.
/// Only the last component is opened without following a link; the macOS
/// Codex launch names a host Codex home the operator owns.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn copy_private(source_dir: &Path, name: &str, target: BorrowedFd<'_>) -> Result<()> {
    let source = source_dir.join(name);
    let opened = nix::fcntl::open(&source, SOURCE_FLAGS, Mode::empty());
    copy_opened(opened, &source.display().to_string(), name, target)
}

/// [`copy_private`] with the source opened relative to `source`, a directory
/// the caller reached through [`walk`], so no component of the source path
/// is followed.
pub(crate) fn copy_private_at(
    source: BorrowedFd<'_>,
    name: &str,
    target: BorrowedFd<'_>,
) -> Result<()> {
    let opened = openat(source, name, SOURCE_FLAGS, Mode::empty());
    copy_opened(opened, name, name, target)
}

/// Copies the opened source `file` (`shown` in errors) into `target` as the
/// new 0600 file `name`; an absent source copies nothing.
fn copy_opened(
    file: nix::Result<OwnedFd>,
    shown: &str,
    name: &str,
    target: BorrowedFd<'_>,
) -> Result<()> {
    let file = match file {
        Ok(file) => file,
        Err(Errno::ENOENT) => return Ok(()),
        Err(Errno::ELOOP) => bail!("{shown} is a symlink; the boundary refuses it"),
        Err(error) => return Err(error).with_context(|| format!("open {shown}")),
    };
    if kind(fstat(&file)?.st_mode) != SFlag::S_IFREG {
        bail!("{shown} is not a regular file");
    }
    let write = OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW;
    let copy = openat(
        target,
        name,
        write | OFlag::O_CLOEXEC,
        Mode::S_IRUSR | Mode::S_IWUSR,
    )
    .with_context(|| format!("create the private {name}"))?;
    fchmod(&copy, Mode::S_IRUSR | Mode::S_IWUSR)?;
    let mut contents = Vec::new();
    std::fs::File::from(file).read_to_end(&mut contents)?;
    std::fs::File::from(copy).write_all(&contents)?;
    Ok(())
}
