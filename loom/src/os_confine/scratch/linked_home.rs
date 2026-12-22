//! Populates the persistent per-tree tool home used where paths cannot be
//! remapped. A stage agent runs as the same user and can write the temporary
//! root, so it can create this directory before loom does or edit it between
//! commands. A planted configuration file there would change what every later
//! check command for the checkout runs, and the name cannot be hidden from a
//! process that can list the root. Every populate therefore acquires an
//! exclusive lock on `<home>.lock` beside the home, reduces the home to the
//! entries managed here through one descriptor opened without following links
//! (so a path swapped during the reset cannot redirect it into another
//! directory), and returns the locked descriptor for the caller to hold until
//! the command ends.
//!
//! Residual: the reset and the command run under `<home>.lock`, so concurrent
//! commands for one checkout run one at a time and each starts from a reset
//! home. An agent that holds the lock file open can stall its own stage's
//! commands, gaining nothing it could not already do to its own gate, while
//! the reset still runs before every command loom starts. Entries an agent
//! writes into the home while a command runs are still not removed until the
//! next command's reset; closing that window needs a home the agent cannot
//! write, which a boundary shared with the same user cannot provide.
//!
//! Known limit: waiting on `<home>.lock` happens while the command already
//! holds its check slot (slot first, home lock second, so the order cannot
//! cycle) and is not seen by the slot-wait clock. The wait therefore counts
//! against the job's deadline, though not against the command's own timeout: a
//! test job whose deadline is its timeout plus 120 s can end as timed out
//! without having run when a gate job holds the home that long. It also counts
//! in the criterion's recorded duration, which `executor::run_prepared_live`
//! times from before the spawn that populates the home. This applies only on a
//! host whose package home lies in the checkout or is unknown (the Linked case).
use crate::fs::no_follow_tree::{entries, kind, open_directory, remove_entry};
use anyhow::{Context, Result};
use nix::dir::Dir;
use nix::errno::Errno;
use nix::fcntl::{open, readlinkat, AtFlags, OFlag, AT_FDCWD};
use nix::sys::stat::{fchmod, fstat, fstatat, Mode, SFlag};
use nix::unistd::symlinkat;
use std::ffi::OsStr;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// Cargo's own state in its home: the package cache locks and the global cache
/// database with its transient SQLite journal. Kept only as regular files.
pub(crate) const STATE_FILES: [&str; 4] = [
    ".package-cache",
    ".package-cache-mutate",
    ".global-cache",
    ".global-cache-journal",
];

/// Lock `<home>.lock`, then leave `home` holding only `sources` as symlinks
/// named after them and the managed regular state files. A source missing on
/// the host gets no entry, so downloads there last one command, as in the
/// mounted home. Returns the locked descriptor; the caller holds it until the
/// command finishes.
pub(super) fn populate(home: &Path, sources: &[(&'static str, PathBuf)]) -> Result<OwnedFd> {
    let lock = acquire_lock(home)?;
    reset_locked(home, sources)?;
    Ok(lock)
}

/// Reset `home` while the caller already holds `<home>.lock`.
pub(super) fn reset_locked(home: &Path, sources: &[(&'static str, PathBuf)]) -> Result<()> {
    let mut directory = open_home(home)?;
    let reset = || format!("reset command tool home {}", home.display());
    for name in entries(&mut directory).with_context(reset)? {
        if !managed(directory.as_fd(), &name, sources) {
            remove_entry(directory.as_fd(), &name, 0).with_context(reset)?;
        }
    }
    for (name, source) in sources {
        link_source(directory.as_fd(), name, source)
            .with_context(|| format!("link {}", home.join(name).display()))?;
    }
    Ok(())
}

/// The sibling lock file `<home>.lock` in the same parent directory as `home`.
fn lock_path(home: &Path) -> Result<PathBuf> {
    let name = home
        .file_name()
        .with_context(|| format!("linked home {} has no directory name", home.display()))?;
    let mut lock_name = name.to_os_string();
    lock_name.push(".lock");
    Ok(match home.parent() {
        Some(parent) => parent.join(lock_name),
        None => PathBuf::from(lock_name),
    })
}

/// Open or create `<home>.lock` without following links, verify it is a
/// regular file owned by this user with mode 0600, and take an exclusive lock.
fn acquire_lock(home: &Path) -> Result<OwnedFd> {
    let path = lock_path(home)?;
    let flags = OFlag::O_RDWR | OFlag::O_CREAT | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    let mode = Mode::S_IRUSR | Mode::S_IWUSR;
    let fd = open(&path, flags, mode).with_context(|| {
        format!(
            "linked home lock {} must be a regular file of this user, not a symlink",
            path.display()
        )
    })?;
    let status =
        fstat(&fd).with_context(|| format!("inspect linked home lock {}", path.display()))?;
    anyhow::ensure!(
        kind(status.st_mode) == SFlag::S_IFREG,
        "linked home lock {} must be a regular file",
        path.display()
    );
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let user = unsafe { libc::geteuid() };
    anyhow::ensure!(
        status.st_uid == user,
        "linked home lock {} is not owned by this user",
        path.display()
    );
    if status.st_mode & 0o777 != 0o600 {
        fchmod(&fd, mode).with_context(|| format!("close linked home lock {}", path.display()))?;
    }
    lock_exclusive(&fd, &path)?;
    Ok(fd)
}

fn lock_exclusive(fd: &OwnedFd, path: &Path) -> Result<()> {
    loop {
        // SAFETY: `fd` is an open descriptor owned by the caller; `LOCK_EX` is a valid flock op.
        if unsafe { libc::flock(fd.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        return Err(error).with_context(|| format!("lock linked home {}", path.display()));
    }
}

/// Create `home` private to this user, or open the existing one only when it
/// is a directory, not a symlink, owned by this user; it is left open to this
/// user alone.
fn open_home(home: &Path) -> Result<Dir> {
    match std::fs::DirBuilder::new().mode(0o700).create(home) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error).with_context(|| format!("create {}", home.display())),
    }
    let directory = open_directory(AT_FDCWD, home).with_context(|| {
        format!(
            "command Cargo home {} must be a directory of this user, not a symlink",
            home.display()
        )
    })?;
    let status = fstat(&directory)?;
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    let user = unsafe { libc::geteuid() };
    anyhow::ensure!(
        status.st_uid == user,
        "command Cargo home {} is not owned by this user",
        home.display()
    );
    if status.st_mode & 0o777 != 0o700 {
        fchmod(&directory, Mode::S_IRWXU)
            .with_context(|| format!("close command Cargo home {}", home.display()))?;
    }
    Ok(directory)
}

/// Source names are settled by `link_source`; state files stay when regular.
fn managed(home: BorrowedFd<'_>, name: &OsStr, sources: &[(&'static str, PathBuf)]) -> bool {
    if sources.iter().any(|(source, _)| name == OsStr::new(source)) {
        return true;
    }
    STATE_FILES.iter().any(|state| name == OsStr::new(state))
        && fstatat(home, name, AtFlags::AT_SYMLINK_NOFOLLOW)
            .is_ok_and(|status| kind(status.st_mode) == SFlag::S_IFREG)
}

/// Point `name` at `source`, replacing any other entry there. Runs under the
/// home's exclusive lock so concurrent commands for one checkout do not race.
fn link_source(home: BorrowedFd<'_>, name: &str, source: &Path) -> nix::Result<()> {
    let linked = || readlinkat(home, name).is_ok_and(|target| Path::new(&target) == source);
    if linked() {
        return Ok(());
    }
    remove_entry(home, OsStr::new(name), 0)?;
    match symlinkat(source, home, name) {
        Err(Errno::EEXIST) if linked() => Ok(()),
        result => result,
    }
}

#[cfg(all(test, unix))]
#[path = "linked_home_tests.rs"]
mod tests;
