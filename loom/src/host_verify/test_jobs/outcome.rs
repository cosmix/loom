//! What a caller reads of a test job: its result and the end of its log.

use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Utc};

use super::{
    job_dir, job_file_rel, job_rel, load_record, TestResult, TestState, LOG_FILE, RECORD_MAX_BYTES,
    RESULT_FILE,
};
use crate::fs::safe_read::{is_not_found, is_regular_no_follow, read_tail};
use crate::host_verify::slot_wait::load_slot_wait;
use crate::host_verify::store_fs::read_json;
use crate::host_verify::{JobKind, JobRecord, JobState};

/// How the runner's detail of a job that passed its deadline starts.
const DEADLINE_DETAIL: &str = "deadline of";
const NO_RESULT: Option<&str> = Some("the job ended without a readable result");

/// What became of a test job; `None` when there is no such job. The settled
/// record decides and the child's own file only adds detail: the child writes
/// it before the runner settles the job, which can still pass its deadline,
/// be cancelled or be interrupted after it.
pub fn load_result(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestResult>> {
    let Some(record) = load_record(work_dir, stage_id, job_id)? else {
        return Ok(None);
    };
    let detail = record.detail.as_deref();
    let bare = |state| settled(work_dir, &record, state, None);
    let result = match record.state {
        JobState::Queued => bare(TestState::Queued),
        JobState::Running => bare(TestState::Running),
        JobState::Failed if detail.is_some_and(|text| text.starts_with(DEADLINE_DETAIL)) => {
            settled(work_dir, &record, TestState::TimedOut, detail)
        }
        JobState::Passed => child_result(work_dir, &record, true),
        JobState::Failed if detail.is_none() => child_result(work_dir, &record, false),
        JobState::Failed | JobState::Cancelled | JobState::Interrupted => settled(
            work_dir,
            &record,
            TestState::Cancelled,
            detail.or(NO_RESULT),
        ),
    }?;
    Ok(Some(result))
}

/// At most `max_bytes` from the end of the job's log, cut on a char boundary;
/// empty when there is no log.
pub fn read_log_tail(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    max_bytes: usize,
) -> Result<String> {
    let rel = job_file_rel(stage_id, job_id, LOG_FILE)?;
    let read = work_dir
        .canonicalize()
        .map_err(anyhow::Error::from)
        .and_then(|root| read_tail(&root, &rel, max_bytes as u64));
    let bytes = match read {
        Ok(bytes) => bytes,
        Err(error) if is_not_found(&error) => return Ok(String::new()),
        Err(error) => return Err(error.context(format!("cannot read {}", rel.display()))),
    };
    // The cut can fall inside a character, which leaves up to three of its bytes.
    let torn = bytes
        .iter()
        .take(3)
        .take_while(|byte| **byte & 0xC0 == 0x80);
    let text = String::from_utf8_lossy(&bytes[torn.count()..]);
    // An invalid byte becomes three, so the text is cut to the bound again.
    let mut start = text.len().saturating_sub(max_bytes);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    Ok(text[start..].to_string())
}

/// The child's result when it agrees with a record that ended `passed`.
fn child_result(work_dir: &Path, record: &JobRecord, passed: bool) -> Result<TestResult> {
    let rel = job_rel(&record.stage_id, &record.id)?.join(RESULT_FILE);
    let saved: Option<TestResult> =
        read_json(work_dir, &rel, RECORD_MAX_BYTES).unwrap_or_else(|error| {
            tracing::warn!(stage = %record.stage_id, job = %record.id,
                error = %format!("{error:#}"), "cannot read a test job's result");
            None
        });
    let agrees = |result: &TestResult| {
        let succeeded = result.state == TestState::Exited && result.exit_code == Some(0);
        succeeded == passed && !matches!(result.state, TestState::Queued | TestState::Running)
    };
    let ended = settled(work_dir, record, TestState::Cancelled, NO_RESULT)?;
    Ok(match saved.filter(agrees) {
        Some(result) => TestResult {
            waited_ms: ended.waited_ms,
            log: result.log.or(ended.log),
            ..result
        },
        None => ended,
    })
}

fn millis(from: DateTime<Utc>, to: DateTime<Utc>) -> u64 {
    u64::try_from((to - from).num_milliseconds()).unwrap_or(0)
}

/// Milliseconds the job waited in the queue and then for a check slot.
pub(crate) fn waited_ms(work_dir: &Path, record: &JobRecord) -> u64 {
    let queued = record
        .started_at
        .map_or(0, |at| millis(record.queued_at, at));
    let slot = load_slot_wait(work_dir, JobKind::Test, &record.stage_id, &record.id)
        .unwrap_or_else(|error| {
            tracing::warn!(stage = %record.stage_id, job = %record.id,
                error = %format!("{error:#}"), "cannot read a test job's slot wait");
            None
        });
    queued.saturating_add(slot.map_or(0, |slot| slot.waited_ms))
}

/// The result the record alone gives.
fn settled(
    work_dir: &Path,
    record: &JobRecord,
    state: TestState,
    reason: Option<&str>,
) -> Result<TestResult> {
    let log = job_dir(work_dir, &record.stage_id, &record.id)?.join(LOG_FILE);
    Ok(TestResult {
        state,
        exit_code: None,
        started_at: record.started_at,
        finished_at: record.finished_at,
        duration_ms: record
            .started_at
            .zip(record.finished_at)
            .map(|(from, to)| millis(from, to)),
        waited_ms: waited_ms(work_dir, record),
        output: String::new(),
        log: is_regular_no_follow(&log).then_some(log),
        reason: reason.map(str::to_string),
    })
}
