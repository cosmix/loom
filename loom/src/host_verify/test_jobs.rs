//! Test jobs live under each stage's `tests/` directory, apart from its gate slots.

use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::child::SUMMARY_MAX_BYTES;
use super::store::{self, StageLock, VERIFICATION_DIR};
use super::store_fs::{
    create_dirs, open_root, read_in, read_json, refuse_unsafe, replace_file, FILE_MODE,
};
use super::submit::quiet::requested_only_by_autorun;
use super::{JobKind, JobRecord, JobState};
use crate::fs::safe_fs::{self, MAX_LOG_BYTES};
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};
use crate::validation::validate_id;

pub const TESTS_DIR: &str = "tests";
pub const REQUEST_FILE: &str = "request.json";
pub const RESULT_FILE: &str = "test-result.json";
pub const LOG_FILE: &str = "output.log";
const RECORD_FILE: &str = "record.json";
const LOCK_FILE: &str = ".lock";
const RECORD_MAX_BYTES: usize = 1024 * 1024;
const DEADLINE_MARGIN_SECS: u64 = 120;
const STORE_FILES: &[&str] = &[
    RECORD_FILE,
    REQUEST_FILE,
    RESULT_FILE,
    "progress.jsonl",
    "result.json",
    "groups",
    "child.log",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestRequest {
    pub stage_id: String,
    pub command: String,
    pub dir: PathBuf,
    pub timeout_secs: u64,
    pub tag: Option<String>,
    /// Only a host-side caller may request every check slot.
    #[serde(default)]
    pub exclusive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestRefusal {
    pub kind: RefusalKind,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalKind {
    Capacity,
    NotLive,
    Permanent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestSubmission {
    Queued { job_id: String },
    Refused(TestRefusal),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestState {
    Queued,
    Running,
    Exited,
    TimedOut,
    Refused,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestResult {
    pub state: TestState,
    pub exit_code: Option<i32>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<u64>,
    pub waited_ms: u64,
    /// The failed-criterion rendering, at most 8 KiB.
    pub output: String,
    /// The full log under the state root.
    pub log: Option<PathBuf>,
    /// Why the job was refused, cancelled or interrupted.
    pub reason: Option<String>,
}

pub fn job_dir(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<PathBuf> {
    Ok(work_dir.join(job_rel(stage_id, job_id)?))
}

pub fn save_record(work_dir: &Path, record: &JobRecord) -> Result<()> {
    ensure!(record.kind == JobKind::Test, "expected a test job record");
    let rel = job_rel(&record.stage_id, &record.id)?.join(RECORD_FILE);
    write_json(work_dir, &rel, record)
}

pub fn load_record(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<JobRecord>> {
    let rel = job_rel(stage_id, job_id)?.join(RECORD_FILE);
    let record: Option<JobRecord> = read_json(work_dir, &rel, RECORD_MAX_BYTES)?;
    if let Some(record) = &record {
        ensure!(record.kind == JobKind::Test, "expected a test job record");
        ensure!(
            record.stage_id == stage_id && record.id == job_id,
            "test job record does not match {}",
            rel.display()
        );
    }
    Ok(record)
}

pub fn save_request(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    request: &TestRequest,
) -> Result<()> {
    let rel = job_rel(stage_id, job_id)?.join(REQUEST_FILE);
    write_json(work_dir, &rel, request)
}

pub fn load_request(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestRequest>> {
    let rel = job_rel(stage_id, job_id)?.join(REQUEST_FILE);
    read_json(work_dir, &rel, RECORD_MAX_BYTES)
}

pub fn save_result(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    result: &TestResult,
) -> Result<()> {
    let rel = job_rel(stage_id, job_id)?.join(RESULT_FILE);
    ensure!(
        result.output.len() <= SUMMARY_MAX_BYTES,
        "test result output exceeds {SUMMARY_MAX_BYTES} bytes"
    );
    write_json(work_dir, &rel, result)
}

pub fn save_job_file(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    name: &str,
    bytes: &[u8],
) -> Result<()> {
    ensure!(!STORE_FILES.contains(&name), "{name} is a store file");
    let rel = job_file_rel(stage_id, job_id, name)?;
    ensure!(
        bytes.len() <= MAX_LOG_BYTES,
        "job file {name} exceeds {MAX_LOG_BYTES} bytes"
    );
    write_job_file(work_dir, &rel, bytes)
}

pub fn load_job_file(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    name: &str,
) -> Result<Option<Vec<u8>>> {
    read_in(
        work_dir,
        &job_file_rel(stage_id, job_id, name)?,
        MAX_LOG_BYTES,
    )
}

pub(crate) fn job_ids(work_dir: &Path, stage_id: &str) -> Result<Vec<String>> {
    let rel = tests_rel(stage_id)?;
    let listed = open_root(work_dir).and_then(|root| list_dir_no_follow(&root, &rel));
    match listed {
        Ok(entries) => Ok(entries
            .into_iter()
            .filter(|(_, kind)| *kind == EntryKind::Directory)
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| store::validate_job_id(name).is_ok())
            .collect()),
        Err(error) if is_not_found(&error) => Ok(Vec::new()),
        Err(error) => Err(error.context(format!("cannot list {}", rel.display()))),
    }
}

/// The queued test jobs that may start now. Those of a stage whose own check still waits to
/// start are left out, and stay queued.
pub(crate) fn queued(work_dir: &Path) -> Result<Vec<JobRecord>> {
    let mut records = records_in_state(work_dir, JobState::Queued)?;
    records.retain(|record| !autorun_check_queued(work_dir, &record.stage_id));
    Ok(records)
}

/// Whether the daemon's own check of the stage waits to start. It recorded the tree's digest when
/// it was submitted, and a test command started beside it could make that digest stale, so the
/// check starts first. A check somebody asked for holds nothing back, and neither does a slot that
/// cannot be read, which the runner reports.
fn autorun_check_queued(work_dir: &Path, stage_id: &str) -> bool {
    matches!(
        store::load_current(work_dir, stage_id),
        Ok(Some(job)) if job.state == JobState::Queued && requested_only_by_autorun(&job)
    )
}

pub(crate) fn running(work_dir: &Path) -> Result<Vec<JobRecord>> {
    records_in_state(work_dir, JobState::Running)
}

pub(crate) fn lock_tests(work_dir: &Path, stage_id: &str) -> Result<StageLock> {
    let rel = tests_rel(stage_id)?;
    let lock = rel.join(LOCK_FILE);
    let root = open_root(work_dir)?;
    refuse_unsafe(&root, &lock)?;
    create_dirs(&root, &rel)?;
    let flags = libc::O_RDWR | libc::O_CREAT;
    let fd = safe_fs::open_safely(root.as_raw_fd(), &lock, flags, FILE_MODE)
        .with_context(|| format!("cannot open the test job lock of stage '{stage_id}'"))?;
    safe_fs::flock_exclusive(&fd)?;
    Ok(StageLock::from_fd(fd))
}

pub(crate) fn deadline_secs(work_dir: &Path, record: &JobRecord) -> Result<u64> {
    let request = load_request(work_dir, &record.stage_id, &record.id)?
        .with_context(|| format!("missing request for test job {}", record.id))?;
    request
        .timeout_secs
        .checked_add(DEADLINE_MARGIN_SECS)
        .with_context(|| format!("deadline overflows for test job {}", record.id))
}

/// A directory request the drain claimed, and the job id its claim holds.
pub(crate) struct Claim<'a> {
    pub(crate) request_id: Option<&'a str>,
    pub(crate) job_id: &'a str,
}

/// Queue the command of a host-side caller.
pub fn submit(work_dir: &Path, request: &TestRequest) -> Result<TestSubmission> {
    queue_test_job(work_dir, request, None)
}

/// Queue a host-side command under a previously stored job id. An existing job is left unchanged.
pub fn submit_as(work_dir: &Path, request: &TestRequest, job_id: &str) -> Result<TestSubmission> {
    store::validate_job_id(job_id)?;
    queue_test_job(
        work_dir,
        request,
        Some(&Claim {
            request_id: None,
            job_id,
        }),
    )
}

fn records_in_state(work_dir: &Path, state: JobState) -> Result<Vec<JobRecord>> {
    let mut records = Vec::new();
    for stage_id in store::stage_ids(work_dir)? {
        let job_ids = match job_ids(work_dir, &stage_id) {
            Ok(job_ids) => job_ids,
            Err(error) => {
                tracing::warn!(%stage_id, %error, "Cannot list test jobs");
                continue;
            }
        };
        for job_id in job_ids {
            match load_record(work_dir, &stage_id, &job_id) {
                Ok(Some(record)) if record.state == state => records.push(record),
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%stage_id, %job_id, %error, "Cannot load test job record")
                }
            }
        }
    }
    Ok(records)
}

fn tests_rel(stage_id: &str) -> Result<PathBuf> {
    validate_id(stage_id)?;
    Ok(Path::new(VERIFICATION_DIR).join(stage_id).join(TESTS_DIR))
}

fn job_rel(stage_id: &str, job_id: &str) -> Result<PathBuf> {
    store::validate_job_id(job_id)?;
    Ok(tests_rel(stage_id)?.join(job_id))
}

fn job_file_rel(stage_id: &str, job_id: &str, name: &str) -> Result<PathBuf> {
    let valid = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-');
    ensure!(
        !name.is_empty() && !name.starts_with('.') && name.bytes().all(valid),
        "job file name {name:?} is not [a-z0-9._-]+ or starts with a dot"
    );
    Ok(job_rel(stage_id, job_id)?.join(name))
}

fn write_json(work_dir: &Path, rel: &Path, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)
        .with_context(|| format!("cannot encode {}", rel.display()))?;
    ensure!(
        bytes.len() <= RECORD_MAX_BYTES,
        "{} exceeds {RECORD_MAX_BYTES} bytes",
        rel.display()
    );
    write_job_file(work_dir, rel, &bytes)
}

fn write_job_file(work_dir: &Path, rel: &Path, bytes: &[u8]) -> Result<()> {
    let root = open_root(work_dir)?;
    create_dirs(&root, rel.parent().context("missing test job directory")?)?;
    replace_file(&root, rel, bytes)
}

pub(crate) mod dir;
pub(crate) mod drain;
mod outcome;
pub(crate) mod publish;
mod queue;
pub(crate) mod refusals;
mod retention;
mod streams;
pub(crate) mod wire;

pub(crate) use outcome::waited_ms;
pub use outcome::{load_result, read_log_tail};
pub(crate) use queue::{cancel_live, live, queue_test_job};
pub(crate) use streams::save_streams;
pub use streams::{load_streams, TestStreams};

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod queue_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod tests;
