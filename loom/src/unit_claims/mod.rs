//! A stage's per-attempt claim records live under `<work_dir>/unit-claims/<stage_id>`.
//! This module only forgets them until stage `stage-start-claims` adds the rest.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

use anyhow::{ensure, Context, Result};
use nix::errno::Errno;
use nix::unistd::{unlinkat, UnlinkatFlags};

use crate::fs::safe_fs;
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};

const DIR: &str = "unit-claims";

/// Remove a stage's claim records, refusing symlinks to either directory.
pub fn forget(work_dir: &Path, stage_id: &str) -> Result<()> {
    crate::validation::validate_id(stage_id).context("invalid stage id")?;
    let root = safe_fs::safe_open_dirfd(
        &work_dir
            .canonicalize()
            .with_context(|| format!("cannot resolve work directory {}", work_dir.display()))?,
    )?;
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let parent = match safe_fs::open_safely(root.as_raw_fd(), Path::new(DIR), flags, 0) {
        Ok(parent) => parent,
        Err(error) if is_not_found(&error) => return Ok(()),
        Err(error) => return Err(error).context("cannot open the unit claims directory"),
    };
    remove_claims_dir(&parent, stage_id)
        .with_context(|| format!("cannot remove unit claims for stage '{stage_id}'"))
}

fn remove_claims_dir(parent: &OwnedFd, name: &str) -> Result<()> {
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let claims = match safe_fs::open_safely(parent.as_raw_fd(), Path::new(name), flags, 0) {
        Ok(claims) => claims,
        Err(error) if is_not_found(&error) => return Ok(()),
        Err(error) => return Err(error),
    };
    for (entry, kind) in list_dir_no_follow(&claims, Path::new(""))? {
        ensure!(
            kind != EntryKind::Directory,
            "unexpected directory {entry:?} in a unit claims directory"
        );
        match unlinkat(&claims, entry.as_os_str(), UnlinkatFlags::NoRemoveDir) {
            Ok(()) | Err(Errno::ENOENT) => {}
            Err(error) => return Err(error.into()),
        }
    }
    match unlinkat(parent, name, UnlinkatFlags::RemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// The line a completion prints when units of the stage are still held.
/// `None` until stage `stage-start-claims` writes the record.
pub fn completion_note(_work_dir: &Path, _stage_id: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests;
