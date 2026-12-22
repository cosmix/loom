//! Which ended test jobs and spent claims a stage keeps.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, TimeDelta, Utc};
use nix::errno::Errno;
use nix::fcntl::AtFlags;
use nix::sys::stat::fstatat;
use nix::unistd::{unlinkat, UnlinkatFlags};

use super::publish::PUBLISHED;
use super::wire::CLAIMS_DIR;
use super::{job_ids, load_job_file, load_record, tests_rel};
use crate::fs::safe_fs::open_safely;
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};
use crate::host_verify::store::awaiting_retire;
use crate::host_verify::store_fs::{open_root, remove_job_dir};
use crate::host_verify::JobRecord;
use crate::validation::lower_hex;

const KEPT_ENDED_JOBS: usize = 20;
/// An answer stays readable this long however many jobs ended after it.
const MIN_AGE: TimeDelta = TimeDelta::minutes(30);
const CLAIM_MAX_AGE: TimeDelta = TimeDelta::hours(24);

/// Remove old ended test jobs of the stage beyond the newest, and old claims.
/// Called under the tests lock. A job whose record does not read is kept.
pub(super) fn prune(work_dir: &Path, stage_id: &str) -> Result<()> {
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let root = open_root(work_dir)?;
    let tests = open_safely(root.as_raw_fd(), &tests_rel(stage_id)?, flags, 0)?;
    let now = Utc::now();
    let mut ended = Vec::new();
    for id in job_ids(work_dir, stage_id)? {
        if let Ok(Some(record)) = load_record(work_dir, stage_id, &id) {
            if record.state.is_terminal() {
                ended.push(record);
            }
        }
    }
    ended.sort_by_key(|record| std::cmp::Reverse(ended_at(record)));
    for record in ended.iter().skip(KEPT_ENDED_JOBS) {
        if now - ended_at(record) > MIN_AGE
            && !awaiting_retire(work_dir, stage_id, &record.id)
            && answered(work_dir, record)?
        {
            remove_job_dir(&tests, &record.id)
                .with_context(|| format!("cannot prune test job {}", record.id))?;
        }
    }
    prune_claims(&tests, now)
}

fn ended_at(record: &JobRecord) -> DateTime<Utc> {
    record.finished_at.unwrap_or(record.queued_at)
}

/// A host-side caller reads the store, so its job waits for no publication.
fn answered(work_dir: &Path, record: &JobRecord) -> Result<bool> {
    if record.requests.is_empty() {
        return Ok(true);
    }
    let marker = load_job_file(work_dir, &record.stage_id, &record.id, PUBLISHED)?;
    Ok(marker.is_some())
}

fn prune_claims(tests: &OwnedFd, now: DateTime<Utc>) -> Result<()> {
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let claims = match open_safely(tests.as_raw_fd(), Path::new(CLAIMS_DIR), flags, 0) {
        Ok(claims) => claims,
        Err(error) if is_not_found(&error) => return Ok(()),
        Err(error) => return Err(error.context("cannot open the claims directory")),
    };
    let oldest = (now - CLAIM_MAX_AGE).timestamp();
    for (name, kind) in list_dir_no_follow(&claims, Path::new(""))? {
        let Some(name) = name.to_str().filter(|name| lower_hex(name, &[32])) else {
            continue;
        };
        if kind != EntryKind::File
            || fstatat(&claims, name, AtFlags::AT_SYMLINK_NOFOLLOW)?.st_mtime >= oldest
        {
            continue;
        }
        match unlinkat(&claims, name, UnlinkatFlags::NoRemoveDir) {
            Ok(()) | Err(Errno::ENOENT) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}
