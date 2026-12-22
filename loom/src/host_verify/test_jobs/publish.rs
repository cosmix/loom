//! The daemon's answers in a stage's request directory.
//!
//! Every worker of the stage can write that directory. Each write here goes through its open
//! handle and creates a name that does not exist: a planted name is recorded as a refusal and
//! never followed or replaced. The copy under the state root stays the authoritative one.

use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::time::SystemTime;

use anyhow::{Context, Result};

use super::drain::listing;
use super::wire::{self, ClaimNote};
use super::{dir, JobRecord, TestResult, TestState, LOG_FILE};
use crate::fs::safe_replace::create_new::publish_new_in_dir;
use crate::fs::stage_store::load_stage;
use crate::git::worktree::{stage_worktree_path, tracks_test_request_dir};
use crate::host_verify::excerpt::head_and_tail;
use crate::models::dispute::truncate_to_byte_limit;

/// The job file that says an ended job was answered, and how.
pub(super) const PUBLISHED: &str = "published";
const FILE_MODE: u32 = 0o600;
const RESULT_MAX_BYTES: usize = 64 * 1024;
const LOG_HEAD_BYTES: usize = 64 * 1024;
const LOG_TAIL_BYTES: usize = 960 * 1024;
/// Past either cap of the directory an answer carries no log copy.
const DIR_MAX_FILES: usize = 96;
const DIR_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Tell the caller which job took its request. A note already there is left as it is.
pub(crate) fn publish_claim(dir: &OwnedFd, request_id: &str, note: &ClaimNote) -> Result<()> {
    let bytes = serde_json::to_vec(note).context("cannot encode the claim note")?;
    let name = wire::claimed_name(request_id);
    publish_new_in_dir(dir, name.as_ref(), &bytes, FILE_MODE)
        .with_context(|| format!("cannot publish {name}"))?;
    Ok(())
}

/// Publish `result`, and `log` cut to about 1 MiB, for request `request_id`. The log goes
/// first, so a caller that sees the result finds the log beside it. A name that exists already
/// is recorded as a refusal and counts as answered; an error means the result is not there.
pub(crate) fn answer(
    dir: &OwnedFd,
    work_dir: &Path,
    stage_id: &str,
    request_id: &str,
    result: &TestResult,
    log: Option<&[u8]>,
) -> Result<()> {
    let result = encode(result)?;
    let publish = |name: &str, bytes: &[u8]| -> Result<bool> {
        let written = publish_new_in_dir(dir, name.as_ref(), bytes, FILE_MODE)
            .with_context(|| format!("cannot publish {name}"))?;
        if !written {
            let reason = format!(
                "result name {name} already exists in the request directory; not overwritten"
            );
            dir::record_refusal(work_dir, stage_id, Some(request_id), &reason);
        }
        Ok(written)
    };
    let mut own_log = None;
    if let Some(log) = log {
        let text = String::from_utf8_lossy(log);
        let cut = head_and_tail(&text, LOG_HEAD_BYTES, LOG_TAIL_BYTES);
        let name = wire::log_name(request_id);
        match publish(&name, cut.as_bytes()) {
            Ok(written) => own_log = written.then_some(name),
            Err(error) => warn(stage_id, "cannot publish a test job's log", &error),
        }
    }
    let published = publish(&wire::result_name(request_id), &result);
    // The next attempt writes both again, and would record loom's own log as a planted name.
    if let (Err(_), Some(name)) = (&published, own_log) {
        if let Err(error) = listing::remove_name(dir, &name) {
            warn(stage_id, "cannot take back a test job's log", &error);
        }
    }
    published.map(drop)
}

/// The result as JSON within its cap. Escaping can make control characters six times as long,
/// so the output, then the reason, is cut until the whole fits.
fn encode(result: &TestResult) -> Result<Vec<u8>> {
    let mut result = result.clone();
    loop {
        let bytes = serde_json::to_vec(&result).context("cannot encode the test result")?;
        if bytes.len() <= RESULT_MAX_BYTES {
            return Ok(bytes);
        }
        let text = match &mut result.reason {
            _ if !result.output.is_empty() => &mut result.output,
            Some(reason) if !reason.is_empty() => reason,
            _ => anyhow::bail!("the test result exceeds {RESULT_MAX_BYTES} bytes"),
        };
        *text = truncate_to_byte_limit(text, text.len() / 2);
    }
}

/// Answer every ended job of `stage_ids` that a request file started and that has no answer
/// yet; returns how many were published. A failure is logged and retried by the next call.
pub(crate) fn publish_ended(work_dir: &Path, repo_root: &Path, stage_ids: &[String]) -> usize {
    let mut published = 0;
    for stage_id in stage_ids {
        match publish_stage(work_dir, repo_root, stage_id) {
            Ok(count) => published += count,
            Err(error) => warn(stage_id, "cannot publish the stage's test jobs", &error),
        }
    }
    published
}

fn publish_stage(work_dir: &Path, repo_root: &Path, stage_id: &str) -> Result<usize> {
    let ended = unanswered(work_dir, stage_id)?;
    if ended.is_empty() {
        return Ok(0);
    }
    let stage = load_stage(stage_id, work_dir)?;
    let opened = stage_worktree_path(&stage, repo_root).and_then(|worktree| {
        let opened = dir::open_request_dir(repo_root, &worktree)?;
        Ok(opened.map(|dir| (dir, worktree)))
    });
    let (dir, worktree) = match opened {
        Ok(Some(opened)) => opened,
        Ok(None) => {
            mark_all(work_dir, &ended, "no request directory");
            return Ok(0);
        }
        Err(error) if may_pass(&error) => return Err(error),
        Err(error) => {
            let reason = format!("cannot answer in the request directory: {error:#}");
            dir::record_refusal(work_dir, stage_id, None, &reason);
            mark_all(work_dir, &ended, "request directory refused");
            return Ok(0);
        }
    };
    let mut room = Room::measure(work_dir, repo_root, &worktree, stage_id, &dir);
    let mut published = 0;
    for record in &ended {
        match publish_job(work_dir, &dir, record, &mut room) {
            Ok(()) => published += 1,
            Err(error) => warn(stage_id, "cannot publish a test job", &error),
        }
    }
    Ok(published)
}

/// The stage's ended jobs that a request file started and that no answer was recorded for.
fn unanswered(work_dir: &Path, stage_id: &str) -> Result<Vec<JobRecord>> {
    let mut ended = Vec::new();
    for job_id in super::job_ids(work_dir, stage_id)? {
        let record = match super::load_record(work_dir, stage_id, &job_id) {
            Ok(Some(record)) => record,
            Ok(None) => continue,
            Err(error) => {
                warn(stage_id, "cannot read a test job's record", &error);
                continue;
            }
        };
        if record.state.is_terminal()
            && request_id(&record).is_some()
            && super::load_job_file(work_dir, stage_id, &job_id, PUBLISHED)?.is_none()
        {
            ended.push(record);
        }
    }
    Ok(ended)
}

/// The id of the request that started the job; `None` for a host caller's job, and for an id
/// that is not of loom's form and so may not name a file.
fn request_id(record: &JobRecord) -> Option<&str> {
    let id = record.requests.first()?;
    wire::request_id_of(&wire::request_name(id)).map(|_| id.as_str())
}

/// Whether opening the directory may succeed on a later tick. A link or another kind of file
/// in its place is refused for good, or the jobs behind it would never count as answered.
fn may_pass(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|cause| !matches!(cause.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)))
}

fn publish_job(work_dir: &Path, dir: &OwnedFd, record: &JobRecord, room: &mut Room) -> Result<()> {
    let (stage_id, job_id) = (record.stage_id.as_str(), record.id.as_str());
    let request_id = request_id(record).context("the job names no request")?;
    let result = super::load_result(work_dir, stage_id, job_id)
        .and_then(|result| result.context("the job has no result"))
        .unwrap_or_else(|error| {
            let reason = format!("the job's result cannot be read: {error:#}");
            dir::refused(TestState::Cancelled, &truncate_to_byte_limit(&reason, 512))
        });
    let mut log =
        super::load_job_file(work_dir, stage_id, job_id, LOG_FILE).unwrap_or_else(|error| {
            warn(stage_id, "cannot read a test job's log", &error);
            None
        });
    if log.is_some() && room.is_over() {
        let reason = "request directory over its cap; log copy withheld";
        dir::record_refusal(work_dir, stage_id, Some(request_id), reason);
        log = None;
    }
    answer(dir, work_dir, stage_id, request_id, &result, log.as_deref())?;
    room.take(log.map_or(0, |log| log.len()));
    super::save_job_file(work_dir, stage_id, job_id, PUBLISHED, b"answered\n")
}

fn mark_all(work_dir: &Path, records: &[JobRecord], how: &str) {
    for record in records {
        let (stage_id, job_id) = (&record.stage_id, &record.id);
        let bytes = format!("{how}\n");
        let saved = super::save_job_file(work_dir, stage_id, job_id, PUBLISHED, bytes.as_bytes());
        if let Err(error) = saved {
            warn(stage_id, "cannot mark a test job as answered", &error);
        }
    }
}

/// What the published names of one request directory hold, kept while answers are added.
struct Room {
    files: usize,
    bytes: u64,
}

impl Room {
    /// Remove the aged names, then count the rest. A directory that cannot be listed counts as
    /// over its cap: the answers go out without their logs.
    fn measure(
        work_dir: &Path,
        repo_root: &Path,
        worktree: &Path,
        stage_id: &str,
        dir: &OwnedFd,
    ) -> Self {
        let mut entries = match listing::scan(dir) {
            Ok(entries) => entries,
            Err(error) => {
                warn(stage_id, "cannot list the request directory", &error);
                return Self {
                    files: usize::MAX,
                    bytes: 0,
                };
            }
        };
        // A name git tracks is the project's own, whatever its form.
        let untracked = matches!(tracks_test_request_dir(repo_root, worktree), Ok(false));
        match listing::live_request_ids(work_dir, stage_id) {
            Ok(live) if untracked => {
                listing::prune_aged(dir, &mut entries, &live, SystemTime::now());
            }
            Ok(_) => {}
            Err(error) => warn(stage_id, "cannot tell which request names to keep", &error),
        }
        let published = entries
            .iter()
            .filter(|entry| wire::request_id_of(&entry.name).is_none());
        published.fold(Self { files: 0, bytes: 0 }, |room, entry| Self {
            files: room.files + 1,
            bytes: room.bytes.saturating_add(entry.len),
        })
    }

    fn is_over(&self) -> bool {
        self.files > DIR_MAX_FILES || self.bytes > DIR_MAX_BYTES
    }

    /// Count an answer whose log had `log` bytes before it was cut.
    fn take(&mut self, log: usize) {
        self.files = self.files.saturating_add(2);
        let copied = log.min(LOG_HEAD_BYTES + LOG_TAIL_BYTES) + RESULT_MAX_BYTES;
        self.bytes = self.bytes.saturating_add(copied as u64);
    }
}

fn warn(stage_id: &str, message: &str, error: &anyhow::Error) {
    tracing::warn!(%stage_id, error = %format!("{error:#}"), "{message}");
}

#[cfg(test)]
#[path = "publish_tests.rs"]
mod tests;
