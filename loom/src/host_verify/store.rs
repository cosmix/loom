//! Host-job state under `<state root>/verification/<stage>/`: the stage's
//! current and waiting records, its lock, and one directory per job holding the
//! copy, progress, result, logs and the criterion process groups. A test job's
//! directory is `tests/<job>/` under the stage.
//!
//! `work_dir` may itself be a symlink (a worktree's `.loom/work`), so it is
//! canonicalized once per call; everything beneath it is opened through
//! `fs::safe_fs` with no symlink followed at any component (`store_fs`). A
//! symlinked `verification`, stage directory, job directory or target file is
//! refused before anything is created or locked. Every write is a temp file
//! renamed into place in the same directory.

use std::borrow::Cow;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};

use super::store_fs::{
    append_locked, create_dirs, ends_with, open_root, read_in, read_json, refuse_unsafe,
    replace_file, FILE_MODE,
};
use super::{test_jobs, CriterionOutcome, JobRecord, JobResult};
use crate::fs::safe_fs::{self, MAX_LOG_BYTES};
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};

pub const VERIFICATION_DIR: &str = "verification";
const CURRENT_FILE: &str = "current.json";
const LOCK_FILE: &str = ".lock";
const RECORD_FILE: &str = "record.json";
const PROGRESS_FILE: &str = "progress.jsonl";
const RESULT_FILE: &str = "result.json";
const GROUPS_FILE: &str = "groups";
const CHILD_LOG_FILE: &str = "child.log";
/// Job files only the store's own functions write.
const STORE_FILES: [&str; 5] = [
    RECORD_FILE,
    PROGRESS_FILE,
    RESULT_FILE,
    GROUPS_FILE,
    CHILD_LOG_FILE,
];
/// `progress.jsonl` takes no outcome past this size but the truncation marker.
const PROGRESS_MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Lines `groups` holds at most, including boot and start-time evidence.
const MAX_GROUPS: usize = 4_096;
const GROUPS_MAX_BYTES: usize = MAX_GROUPS * 192;
const RECORD_MAX_BYTES: usize = 1024 * 1024;
const TRUNCATION_LINE: &[u8] = b"\n[truncated at 4 MiB]\n";

/// The flocked `verification/<stage>/.lock`; dropping it unlocks.
pub struct StageLock {
    _fd: OwnedFd,
}

impl StageLock {
    pub(super) fn from_fd(fd: OwnedFd) -> Self {
        Self { _fd: fd }
    }
}

/// `<work_dir>/verification/<stage_id>`, for a valid stage id.
pub fn stage_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf> {
    Ok(work_dir.join(stage_rel(stage_id)?))
}

/// The test or gate job directory, for valid ids.
pub fn job_dir(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<PathBuf> {
    Ok(work_dir.join(job_rel(work_dir, stage_id, job_id)?))
}

/// Take the stage's lock, creating its directory. Read-modify-write of
/// `current.json` and `pending.json` happens only under it.
pub fn lock_stage(work_dir: &Path, stage_id: &str) -> Result<StageLock> {
    let rel = stage_rel(stage_id)?;
    let lock = rel.join(LOCK_FILE);
    let root = open_root(work_dir)?;
    refuse_unsafe(&root, &lock)?;
    create_dirs(&root, &rel)?;
    let flags = libc::O_RDWR | libc::O_CREAT;
    let fd = safe_fs::open_safely(root.as_raw_fd(), &lock, flags, FILE_MODE)
        .with_context(|| format!("cannot open the lock of stage '{stage_id}'"))?;
    safe_fs::flock_exclusive(&fd)?;
    Ok(StageLock::from_fd(fd))
}

pub fn load_current(work_dir: &Path, stage_id: &str) -> Result<Option<JobRecord>> {
    read_json(
        work_dir,
        &stage_rel(stage_id)?.join(CURRENT_FILE),
        RECORD_MAX_BYTES,
    )
}

/// The record that decides whether job `job_id` may still run: the stage's
/// current record, or, for a test job (it never holds the current slot), its
/// own record. The current record is returned whichever job it names, so a
/// caller still sees that another job took the slot.
pub(crate) fn live_record(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
) -> Result<Option<JobRecord>> {
    if let Some(record) = test_jobs::load_record(work_dir, stage_id, job_id)? {
        return Ok(Some(record));
    }
    load_current(work_dir, stage_id)
}

/// Write `record` as its stage's current record and as `<job dir>/record.json`,
/// creating the job directory.
pub fn save_current(work_dir: &Path, record: &JobRecord) -> Result<()> {
    slots::save_slot(work_dir, record, Some(CURRENT_FILE))
}

/// The stage's current record when relay request `request_id` queued or
/// joined it.
pub fn job_for_request(
    work_dir: &Path,
    stage_id: &str,
    request_id: &str,
) -> Result<Option<JobRecord>> {
    let current = load_current(work_dir, stage_id)?;
    Ok(current.filter(|record| record.requests.iter().any(|id| id == request_id)))
}

pub fn load_job_record(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<JobRecord>> {
    let rel = job_rel(work_dir, stage_id, job_id)?.join(RECORD_FILE);
    read_json(work_dir, &rel, RECORD_MAX_BYTES)
}

/// Append one outcome line to `progress.jsonl`. Past 2 MiB the file takes
/// one final `progress-truncated` outcome and ignores every later append.
pub fn append_progress(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    outcome: &CriterionOutcome,
) -> Result<()> {
    let rel = job_rel(work_dir, stage_id, job_id)?.join(PROGRESS_FILE);
    let line = json_line(outcome)?;
    let marker = json_line(&CriterionOutcome {
        label: "progress-truncated".to_string(),
        passed: false,
        summary: "progress truncated at 2 MiB".to_string(),
        log: None,
        duration_ms: None,
        origin: None,
    })?;
    append_locked(&open_root(work_dir)?, &rel, |file, len| {
        if ends_with(file, len, &marker)? {
            Ok(None)
        } else if len.saturating_add(line.len() as u64) <= PROGRESS_MAX_BYTES {
            Ok(Some(line))
        } else {
            Ok(Some(marker))
        }
    })
}

pub fn read_progress(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
) -> Result<Vec<CriterionOutcome>> {
    let rel = job_rel(work_dir, stage_id, job_id)?.join(PROGRESS_FILE);
    let max = PROGRESS_MAX_BYTES as usize + RECORD_MAX_BYTES;
    let Some(bytes) = read_in(work_dir, &rel, max)? else {
        return Ok(Vec::new());
    };
    bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).context("malformed progress line"))
        .collect()
}

pub fn save_result(work_dir: &Path, stage_id: &str, result: &JobResult) -> Result<()> {
    let job = job_rel(work_dir, stage_id, &result.job_id)?;
    let bytes = serde_json::to_vec_pretty(result).context("cannot encode the job result")?;
    let root = open_root(work_dir)?;
    create_dirs(&root, &job)?;
    replace_file(&root, &job.join(RESULT_FILE), &bytes)
}

pub fn load_result(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<JobResult>> {
    let rel = job_rel(work_dir, stage_id, job_id)?.join(RESULT_FILE);
    read_json(work_dir, &rel, MAX_LOG_BYTES)
}

/// Write a criterion's full output to `<job dir>/<label>.log` and return the
/// file name. Output past `MAX_LOG_BYTES` is cut so that it and the final
/// `[truncated at 4 MiB]` line fit within it.
pub fn save_criterion_log(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    label: &str,
    bytes: &[u8],
) -> Result<String> {
    let name = criterion_log_name(label)?;
    let rel = job_rel(work_dir, stage_id, job_id)?.join(&name);
    replace_file(&open_root(work_dir)?, &rel, &capped_log(bytes))?;
    Ok(name)
}

/// `<label>.log`, for a label of `[a-z0-9:_-]+` that names no store file.
fn criterion_log_name(label: &str) -> Result<String> {
    let valid = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b':' | b'_' | b'-');
    ensure!(
        !label.is_empty() && label.bytes().all(valid),
        "criterion label {label:?} is not [a-z0-9:_-]+"
    );
    let name = format!("{label}.log");
    ensure!(
        !STORE_FILES.contains(&name.as_str()),
        "{name} is a store file"
    );
    Ok(name)
}

/// Write `<job dir>/<name>` atomically; `name` is `[a-z0-9._-]+`, does not
/// start with a dot (the lock and the temp files do) and names no store file.
pub fn save_job_file(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    name: &str,
    bytes: &[u8],
) -> Result<()> {
    ensure!(!STORE_FILES.contains(&name), "{name} is a store file");
    let rel = job_file_rel(work_dir, stage_id, job_id, name)?;
    ensure!(
        bytes.len() <= MAX_LOG_BYTES,
        "job file {name} exceeds {MAX_LOG_BYTES} bytes"
    );
    let root = open_root(work_dir)?;
    let job = rel.parent().context("job file has no parent directory")?;
    create_dirs(&root, job)?;
    replace_file(&root, &rel, bytes)
}

pub fn load_job_file(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    name: &str,
) -> Result<Option<Vec<u8>>> {
    read_in(
        work_dir,
        &job_file_rel(work_dir, stage_id, job_id, name)?,
        MAX_LOG_BYTES,
    )
}

mod groups;
mod live_log;
mod order;
mod retention;
mod slots;
mod test_files;
#[cfg(test)]
pub(crate) use groups::append_group;
pub(super) use groups::load_group_anchors;
pub use groups::load_groups;
pub(crate) use groups::start_guarded_group;
pub(crate) use live_log::{open_live_log, unfinished_logs};
pub(crate) use order::{last_submission_order, next_submission_order};
pub(in crate::host_verify) use retention::awaiting_retire;
pub(crate) use retention::{cancelled_after_start, prune_jobs};
pub(crate) use slots::{clear_pending, load_pending, save_job_copy, save_pending};
pub(super) use test_files::{save_record_file, save_record_result};

/// Open `<job dir>/child.log` for appending (and reading its tail), creating it.
pub(crate) fn open_child_log(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<File> {
    let rel = job_rel(work_dir, stage_id, job_id)?.join(CHILD_LOG_FILE);
    let root = open_root(work_dir)?;
    let flags = libc::O_RDWR | libc::O_APPEND | libc::O_CREAT;
    let fd = safe_fs::open_safely(root.as_raw_fd(), &rel, flags, FILE_MODE)
        .with_context(|| format!("cannot open {}", rel.display()))?;
    Ok(File::from(fd))
}

/// Every stage with a directory under `verification/`, by valid id.
pub(crate) fn stage_ids(work_dir: &Path) -> Result<Vec<String>> {
    let root = match open_root(work_dir) {
        Err(error) if is_not_found(&error) => return Ok(Vec::new()),
        root => root?,
    };
    match list_dir_no_follow(&root, Path::new(VERIFICATION_DIR)) {
        Ok(entries) => Ok(entries
            .into_iter()
            .filter(|(_, kind)| *kind == EntryKind::Directory)
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| crate::validation::validate_id(name).is_ok())
            .collect()),
        Err(error) if is_not_found(&error) => Ok(Vec::new()),
        Err(error) => Err(error.context("cannot list the verification directory")),
    }
}

/// Job directories under one stage, including jobs superseded as current.
pub(crate) fn job_ids(work_dir: &Path, stage_id: &str) -> Result<Vec<String>> {
    let root = open_root(work_dir)?;
    let stage = stage_rel(stage_id)?;
    let entries = list_dir_no_follow(&root, &stage)?;
    Ok(entries
        .into_iter()
        .filter(|(_, kind)| *kind == EntryKind::Directory)
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| validate_job_id(name).is_ok())
        .collect())
}

/// A job id is exactly 32 lowercase hex digits.
pub(crate) fn validate_job_id(job_id: &str) -> Result<()> {
    if crate::validation::lower_hex(job_id, &[32]) {
        return Ok(());
    }
    bail!("job id {job_id:?} is not 32 lowercase hex digits")
}

fn stage_rel(stage_id: &str) -> Result<PathBuf> {
    crate::validation::validate_id(stage_id)?;
    Ok(Path::new(VERIFICATION_DIR).join(stage_id))
}

fn job_rel(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<PathBuf> {
    validate_job_id(job_id)?;
    let stage = stage_rel(stage_id)?;
    let test = stage.join(test_jobs::TESTS_DIR).join(job_id);
    // This lookup selects a path. Store I/O still opens it without following links.
    if std::fs::symlink_metadata(work_dir.join(&test)).is_ok_and(|metadata| metadata.is_dir()) {
        return Ok(test);
    }
    Ok(stage.join(job_id))
}

fn job_file_rel(work_dir: &Path, stage_id: &str, job_id: &str, name: &str) -> Result<PathBuf> {
    let valid = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-');
    ensure!(
        !name.is_empty() && !name.starts_with('.') && name.bytes().all(valid),
        "job file name {name:?} is not [a-z0-9._-]+ or starts with a dot"
    );
    Ok(job_rel(work_dir, stage_id, job_id)?.join(name))
}

fn json_line(outcome: &CriterionOutcome) -> Result<Vec<u8>> {
    let mut line = serde_json::to_vec(outcome).context("cannot encode the outcome")?;
    line.push(b'\n');
    Ok(line)
}

fn capped_log(bytes: &[u8]) -> Cow<'_, [u8]> {
    if bytes.len() <= MAX_LOG_BYTES {
        return Cow::Borrowed(bytes);
    }
    let mut capped = bytes[..MAX_LOG_BYTES - TRUNCATION_LINE.len()].to_vec();
    capped.extend_from_slice(TRUNCATION_LINE);
    Cow::Owned(capped)
}
