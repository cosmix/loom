//! What a stage remembers about its attempt beside the gate results: the ended
//! runs that answer later requests and the daemon's markers. A retry, a reset
//! or a new worktree drops them all.

use std::os::fd::AsRawFd;
use std::path::Path;

use anyhow::{Context, Result};

use super::quiet::{stage_rel, MARKER_FILE, QUIET_FILE};
use crate::fs::safe_fs;
use crate::fs::safe_read::list_dir_no_follow;
use crate::host_verify::store_fs::{open_root, read_in, replace_file};
use crate::host_verify::{store, JobRecord};

/// The last submission order of the discarded attempt: a job up to it that
/// ends, or is only now seen to have ended, is not remembered.
const FLOOR_FILE: &str = ".forgotten-order";

/// Drop the stage's remembered runs and daemon markers. The caller holds the
/// stage lock, under which [`super::recorded::remember_run`] writes.
pub(crate) fn forget_locked(work_dir: &Path, stage_id: &str) -> Result<()> {
    let dir = stage_rel(stage_id)?;
    let root = open_root(work_dir)?;
    let floor = store::last_submission_order(work_dir, stage_id)?;
    if floor > 0 {
        replace_file(&root, &dir.join(FLOOR_FILE), floor.to_string().as_bytes())?;
    }
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let stage = safe_fs::open_safely(root.as_raw_fd(), &dir, flags, 0)?;
    for (name, _) in list_dir_no_follow(&stage, Path::new(""))? {
        let Some(name) = name.to_str() else {
            continue;
        };
        let remembered = name.starts_with("recorded-") && name.ends_with(".json");
        if remembered || name == MARKER_FILE || name == QUIET_FILE {
            safe_fs::safe_remove_in_workdir(root.as_raw_fd(), &dir.join(name))
                .with_context(|| format!("cannot remove {name}"))?;
        }
    }
    Ok(())
}

/// Whether `record` belongs to an attempt the stage has since discarded.
pub(super) fn forgotten(work_dir: &Path, record: &JobRecord) -> Result<bool> {
    let rel = stage_rel(&record.stage_id)?.join(FLOOR_FILE);
    let Some(bytes) = read_in(work_dir, &rel, 32)? else {
        return Ok(false);
    };
    let floor: u64 = std::str::from_utf8(&bytes)?
        .parse()
        .context("invalid forgotten submission order")?;
    Ok(record.submission_order <= floor)
}
