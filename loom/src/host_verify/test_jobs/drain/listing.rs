//! Loom's own names in a stage's request directory, listed under a cap and
//! pruned by age. Any other name is the project's: it is counted and nothing
//! else, never inspected and never removed.

use std::collections::HashSet;
use std::ffi::CStr;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use nix::dir::Dir;
use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag};
use nix::sys::stat::{fstatat, FileStat, Mode};
use nix::unistd::{unlinkat, UnlinkatFlags};

use super::super::{job_ids, load_job_file, load_record, publish::PUBLISHED, wire};
use crate::fs::safe_read::{kind_of_mode, EntryKind};
use crate::git::worktree::is_test_request_name;

/// Request names and names of the project read in one listing.
pub(super) const MAX_NAMES: usize = 4096;
/// Published and CLI names do not count toward `MAX_NAMES`, or a directory
/// full of them would hide a request. This bounds what a flood of them can
/// cost the daemon's tick.
const MAX_LISTED: usize = 64 * 1024;
const PUBLISHED_MAX_AGE: Duration = Duration::from_secs(30 * 60);

/// A name of loom's form that is no directory, as `lstat` saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::host_verify::test_jobs) struct Entry {
    pub(in crate::host_verify::test_jobs) name: String,
    pub(in crate::host_verify::test_jobs) modified: SystemTime,
    pub(in crate::host_verify::test_jobs) len: u64,
}

impl Entry {
    /// The id when this name is a request.
    pub(super) fn request_id(&self) -> Option<&str> {
        wire::request_id_of(&self.name)
    }

    /// A published or CLI name past its age. A request is never pruned: the
    /// drain answers it.
    pub(super) fn aged(&self, now: SystemTime) -> bool {
        self.request_id().is_none() && age(self.modified, now) > PUBLISHED_MAX_AGE
    }
}

pub(super) struct Listing {
    pub(super) entries: Vec<Entry>,
    /// The cap the listing stopped at, so names may be missing from it.
    pub(super) capped: Option<usize>,
}

/// How long ago `modified` was; zero for a time in the future.
pub(super) fn age(modified: SystemTime, now: SystemTime) -> Duration {
    now.duration_since(modified).unwrap_or_default()
}

/// Loom's names in the open directory `dir`.
pub(in crate::host_verify::test_jobs) fn scan(dir: &OwnedFd) -> Result<Vec<Entry>> {
    Ok(scan_capped(dir)?.entries)
}

pub(super) fn scan_capped(dir: &OwnedFd) -> Result<Listing> {
    // Opened anew: a duplicate of the handle would share its read position.
    let flags = OFlag::O_DIRECTORY | OFlag::O_RDONLY | OFlag::O_CLOEXEC;
    let mut names =
        Dir::openat(dir, ".", flags, Mode::empty()).context("cannot open the request directory")?;
    let mut listing = Listing {
        entries: Vec::new(),
        capped: None,
    };
    let (mut counted, mut listed) = (0, 0);
    for name in names.iter() {
        let name = name.context("cannot read the request directory")?;
        let raw = name.file_name();
        if matches!(raw.to_bytes(), b"." | b"..") {
            continue;
        }
        let own = raw.to_str().ok().filter(|name| is_test_request_name(name));
        let uncounted = own.is_some_and(|name| wire::request_id_of(name).is_none());
        if let Some(cap) = cap_reached(listed, counted, uncounted) {
            listing.capped = Some(cap);
            break;
        }
        listed += 1;
        counted += usize::from(!uncounted);
        if let Some(own) = own {
            listing.entries.extend(inspect(dir, raw, own)?);
        }
    }
    Ok(listing)
}

/// The cap that keeps one more name out of the listing, after `listed` names of which `counted`
/// count toward [`MAX_NAMES`].
pub(super) fn cap_reached(listed: usize, counted: usize, uncounted: bool) -> Option<usize> {
    if listed == MAX_LISTED {
        return Some(MAX_LISTED);
    }
    (!uncounted && counted == MAX_NAMES).then_some(MAX_NAMES)
}

/// `None` when the name is gone, or names a directory: loom creates none.
fn inspect(dir: &OwnedFd, raw: &CStr, name: &str) -> Result<Option<Entry>> {
    let stat = match fstatat(dir, raw, AtFlags::AT_SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(Errno::ENOENT) => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("cannot inspect {name}")),
    };
    if kind_of_mode(stat.st_mode) == EntryKind::Directory {
        return Ok(None);
    }
    Ok(Some(Entry {
        name: name.to_string(),
        modified: modified_at(&stat),
        len: u64::try_from(stat.st_size).unwrap_or(0),
    }))
}

/// `st_mtime`; the epoch for a time before it.
fn modified_at(stat: &FileStat) -> SystemTime {
    let secs = u64::try_from(stat.st_mtime).unwrap_or(0);
    let nanos = u32::try_from(stat.st_mtime_nsec).unwrap_or(0);
    UNIX_EPOCH
        .checked_add(Duration::new(secs, nanos.min(999_999_999)))
        .unwrap_or(UNIX_EPOCH)
}

/// Remove the published and CLI names older than 30 minutes, from the
/// directory and from `entries`. The claim note of a request in `live`, and
/// every resume marker while `live` holds any, stay: their callers find a
/// long job again through them.
pub(in crate::host_verify::test_jobs) fn prune_aged(
    dir: &OwnedFd,
    entries: &mut Vec<Entry>,
    live: &HashSet<String>,
    now: SystemTime,
) {
    let notes: HashSet<String> = live.iter().map(|id| wire::claimed_name(id)).collect();
    let marker = wire::pending_name("");
    entries.retain(|entry| {
        let kept = notes.contains(&entry.name) || (!live.is_empty() && is_marker(entry, &marker));
        if kept || !entry.aged(now) {
            return true;
        }
        match remove_name(dir, &entry.name) {
            Ok(()) => false,
            Err(error) => {
                tracing::debug!(name = %entry.name, %error, "Cannot prune a request name");
                true
            }
        }
    });
}

fn is_marker(entry: &Entry, suffix: &str) -> bool {
    entry.name.ends_with(suffix)
}

/// `unlinkat` through the handle: a link is removed as itself, and a name
/// already gone is no error.
pub(in crate::host_verify::test_jobs) fn remove_name(dir: &OwnedFd, name: &str) -> Result<()> {
    match unlinkat(dir, name, UnlinkatFlags::NoRemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(error) => Err(error).with_context(|| format!("cannot remove {name}")),
    }
}

/// The request ids of the stage's jobs that have not ended, or have ended and
/// are not yet published.
pub(in crate::host_verify::test_jobs) fn live_request_ids(
    work_dir: &Path,
    stage_id: &str,
) -> Result<HashSet<String>> {
    let mut live = HashSet::new();
    for job_id in job_ids(work_dir, stage_id)? {
        let Some(record) = load_record(work_dir, stage_id, &job_id)? else {
            continue;
        };
        let Some(request_id) = record.requests.first() else {
            continue;
        };
        if !record.state.is_terminal()
            || load_job_file(work_dir, stage_id, &job_id, PUBLISHED)?.is_none()
        {
            live.insert(request_id.clone());
        }
    }
    Ok(live)
}
