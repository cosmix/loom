//! Shared lock for dispute filing and retirement.
use crate::fs::safe_fs::{flock_exclusive, open_safely, safe_open_dirfd};
use crate::fs::stage_admission::{flock_within, DAEMON_LOCK_WAIT};
use anyhow::{Context, Result};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;
use std::time::Duration;

/// Take the per-stage lock that serialises dispute filings for the stage
/// whose dispute directory is `stage_dir`, creating the directory and its
/// `.lock` file if needed. The lock is held until the descriptor drops.
pub(crate) fn lock_stage_dispute_dir(stage_dir: &Path) -> Result<OwnedFd> {
    let lock = open_lock_file(stage_dir)?;
    flock_exclusive(&lock)
        .with_context(|| format!("Failed to acquire dispute lock at {}", stage_dir.display()))?;
    Ok(lock)
}

/// [`lock_stage_dispute_dir`] for the daemon's scheduling thread: an error once
/// another process has held the lock for `DAEMON_LOCK_WAIT`.
pub(crate) fn lock_stage_dispute_dir_for_daemon(stage_dir: &Path) -> Result<OwnedFd> {
    let lock = open_lock_file(stage_dir)?;
    flock_within(&lock, DAEMON_LOCK_WAIT)
        .with_context(|| format!("Failed to acquire dispute lock at {}", stage_dir.display()))?;
    Ok(lock)
}

/// The stage dispute lock for a stage session, which cannot write the state
/// directory: opens the existing `.lock` read-only (never creating it) and
/// takes it exclusively within `limit`.
pub(crate) fn lock_stage_dispute_dir_for_session(
    stage_dir: &Path,
    limit: Duration,
) -> Result<OwnedFd> {
    let dirfd = safe_open_dirfd(stage_dir)?;
    let lock = open_safely(dirfd.as_raw_fd(), Path::new(".lock"), libc::O_RDONLY, 0)
        .with_context(|| format!("Failed to open {}", stage_dir.join(".lock").display()))?;
    flock_within(&lock, limit)
        .with_context(|| format!("Failed to acquire dispute lock at {}", stage_dir.display()))?;
    Ok(lock)
}

fn open_lock_file(stage_dir: &Path) -> Result<OwnedFd> {
    std::fs::create_dir_all(stage_dir)
        .with_context(|| format!("Failed to create {}", stage_dir.display()))?;
    let dirfd = safe_open_dirfd(stage_dir)?;
    open_safely(
        dirfd.as_raw_fd(),
        Path::new(".lock"),
        libc::O_RDWR | libc::O_CREAT,
        0o600,
    )
    .with_context(|| format!("Failed to open {}", stage_dir.join(".lock").display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_takes_the_daemon_lock_only_once_it_is_free() {
        let tmp = tempfile::TempDir::new().unwrap();
        let stage_dir = tmp.path().join("s1");
        let held = lock_stage_dispute_dir_for_daemon(&stage_dir).unwrap();
        let limit = Duration::from_millis(50);

        assert!(lock_stage_dispute_dir_for_session(&stage_dir, limit).is_err());
        drop(held);
        lock_stage_dispute_dir_for_session(&stage_dir, limit).unwrap();
    }

    #[test]
    fn a_session_never_creates_the_lock_file() {
        let tmp = tempfile::TempDir::new().unwrap();

        assert!(lock_stage_dispute_dir_for_session(tmp.path(), Duration::ZERO).is_err());
        assert!(!tmp.path().join(".lock").exists());
    }
}
