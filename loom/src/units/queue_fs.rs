//! The paths of a stage's queue and the locks the unit files are written under.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::fs::safe_fs;
use crate::host_verify::store_fs;
use crate::validation::validate_stage_id;

const UNITS_DIR: &str = "units";
pub(super) const QUEUE_FILE: &str = "queue.json";
const LOCK_FILE: &str = "queue.lock";
const LOCK_MODE: u32 = 0o600;

/// `<work_dir>/units`.
pub fn units_dir(work_dir: &Path) -> PathBuf {
    work_dir.join(UNITS_DIR)
}

/// `<work_dir>/units/<stage_id>`, for a valid stage id.
pub fn stage_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf> {
    Ok(work_dir.join(stage_rel(stage_id)?))
}

/// The directory of every stage's unit files, relative to the work directory.
pub(super) fn units_rel() -> &'static Path {
    Path::new(UNITS_DIR)
}

/// The stage's unit directory relative to the work directory, for a valid id.
pub(super) fn stage_rel(stage_id: &str) -> Result<PathBuf> {
    validate_stage_id(stage_id)?;
    Ok(units_rel().join(stage_id))
}

pub(super) fn queue_rel(stage_id: &str) -> Result<PathBuf> {
    Ok(stage_rel(stage_id)?.join(QUEUE_FILE))
}

pub(super) fn lock_rel(stage_id: &str) -> Result<PathBuf> {
    Ok(stage_rel(stage_id)?.join(LOCK_FILE))
}

/// Runs `f` with a descriptor on the state root while an exclusive flock is
/// held on `lock_rel` (relative to the work directory; its parent
/// directories are created with `store_fs::create_dirs`, the file with mode 0o600).
pub(in crate::units) fn with_lock<T>(
    work_dir: &Path,
    lock_rel: &Path,
    f: impl FnOnce(&OwnedFd) -> Result<T>,
) -> Result<T> {
    let root = store_fs::open_root(work_dir)?;
    store_fs::refuse_unsafe(&root, lock_rel)?;
    if let Some(parent) = lock_rel.parent() {
        store_fs::create_dirs(&root, parent)?;
    }
    let flags = libc::O_RDWR | libc::O_CREAT;
    let lock = safe_fs::open_safely(root.as_raw_fd(), lock_rel, flags, LOCK_MODE)
        .with_context(|| format!("cannot open the lock {}", lock_rel.display()))?;
    safe_fs::flock_exclusive(&lock)?;
    f(&root)
}
