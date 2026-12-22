//! Retain job directories needed for result application or process retirement.

use std::os::fd::AsRawFd;
use std::path::Path;

use anyhow::{Context, Result};
use nix::fcntl::AtFlags;
use nix::sys::stat::fstatat;

use super::super::store_fs::{open_root, remove_job_dir};
use super::super::{JobRecord, JobState};
use super::{
    groups, load_group_anchors, load_job_file, load_job_record, stage_rel, validate_job_id,
};
use crate::fs::safe_fs;
use crate::fs::safe_read::{list_dir_no_follow, EntryKind};
use crate::host_verify::submit::recorded::RECORDED_FROM_FILE;

/// Run directories a stage keeps; older ones go when a job is queued.
const KEPT_JOB_DIRS: usize = 3;
/// Directories of recorded answers a stage keeps. They ran nothing, so they
/// never count against the runs.
const KEPT_ANSWER_DIRS: usize = 2;

/// Remove old applied job directories: recorded answers beyond the newest two,
/// then runs beyond the three newest, never the newest run of a kind. An
/// unmarked job may still need application after `current.json` advances or a
/// restart.
pub(crate) fn prune_jobs(work_dir: &Path, stage_id: &str, keep: &str) -> Result<()> {
    let rel = stage_rel(stage_id)?;
    let root = open_root(work_dir)?;
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let stage = safe_fs::open_safely(root.as_raw_fd(), &rel, flags, 0)?;
    let mut jobs = Vec::new();
    for (name, kind) in list_dir_no_follow(&stage, Path::new(""))? {
        let Some(name) = name.to_str().filter(|name| validate_job_id(name).is_ok()) else {
            continue;
        };
        if kind == EntryKind::Directory {
            let stat = fstatat(&stage, name, AtFlags::AT_SYMLINK_NOFOLLOW)?;
            jobs.push(((stat.st_mtime, stat.st_mtime_nsec), name.to_string()));
        }
    }
    jobs.sort_unstable_by(|a, b| b.cmp(a));
    let newest_first = jobs.into_iter().map(|(_, name)| name);
    for name in surplus(work_dir, stage_id, newest_first)? {
        if name != keep
            && load_job_file(work_dir, stage_id, &name, "applied")?.is_some()
            && !awaiting_retire(work_dir, stage_id, &name)
            && !load_group_anchors(work_dir, stage_id, &name)?
                .iter()
                .any(groups::GroupAnchorAddress::is_live)
        {
            remove_job_dir(&stage, &name)
                .with_context(|| format!("cannot prune job directory {name}"))?;
        }
    }
    Ok(())
}

/// The directories of `newest_first` that are no longer wanted, answers first.
fn surplus(
    work_dir: &Path,
    stage_id: &str,
    newest_first: impl Iterator<Item = String>,
) -> Result<Vec<String>> {
    let (mut answers, mut runs) = (Vec::new(), Vec::new());
    for name in newest_first {
        match load_job_file(work_dir, stage_id, &name, RECORDED_FROM_FILE)? {
            Some(_) => answers.push(name),
            None => runs.push(name),
        }
    }
    let mut kinds = Vec::new();
    let mut old_runs = Vec::new();
    for (position, name) in runs.into_iter().enumerate() {
        // An unreadable record names no kind, so it is kept only by its age.
        let kind = load_job_record(work_dir, stage_id, &name)
            .ok()
            .flatten()
            .map(|record| record.kind);
        let newest_of_kind = kind.is_some_and(|kind| !kinds.contains(&kind));
        kinds.extend(kind);
        if position >= KEPT_JOB_DIRS && !newest_of_kind {
            old_runs.push(name);
        }
    }
    let mut surplus = answers.split_off(answers.len().min(KEPT_ANSWER_DIRS));
    surplus.append(&mut old_runs);
    Ok(surplus)
}

/// How long after `finished_at` a cancelled job that ran may still be held by
/// the runner. The runner retires it on its next tick, which assumes the
/// orchestrator ticks well inside this (its `poll_interval` is 5 s).
const RETIRE_GRACE_SECS: i64 = 60;

/// Whether a cancelled job's child may have been spawned: the runner sets
/// `started_at` before the spawn and `pid` only after it.
pub(crate) fn cancelled_after_start(record: &JobRecord) -> bool {
    record.state == JobState::Cancelled && record.started_at.is_some()
}

/// Whether the runner may still need the job directory: a non-terminal job,
/// or a cancelled one that started and ended within the grace. The
/// runner's `retire` reads the job's `groups` file to kill its criteria, so
/// pruning the directory first would orphan them. An unreadable record is
/// not protected, so a corrupt directory cannot pin itself forever.
pub(in crate::host_verify) fn awaiting_retire(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
) -> bool {
    let Ok(Some(record)) = load_job_record(work_dir, stage_id, job_id) else {
        return false;
    };
    if !record.state.is_terminal() {
        return true;
    }
    let recent = record
        .finished_at
        .is_none_or(|at| (chrono::Utc::now() - at).num_seconds() < RETIRE_GRACE_SECS);
    cancelled_after_start(&record) && recent
}
