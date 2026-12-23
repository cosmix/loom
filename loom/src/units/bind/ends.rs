//! What a Claude worker's transcript says: its prompt's first line and its end (CU3, CU4).

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use serde_json::Value;

use super::{ClaudeEnd, MAX_HEAD_BYTES};
use crate::agent_state::progress::{block_text, block_type, entry_type};
use crate::fs::safe_read::open_regular_no_follow;
use crate::subagent_lifecycle::claude_running::{
    proven_transcript, recently_active, unpaired_start_bound, worker_handed_back, StartedWorker,
};
use crate::subagent_lifecycle::{LifecycleIndex, WorkerOutcome};
use crate::utils::text::single_line;

/// A worker with no stop, no handback and no transcript growth for this long has
/// ended, whatever smaller bound the stage sets: a foreground command of ten
/// minutes writes nothing while it runs.
const MIN_SILENCE_SECS: i64 = 1_800;
/// The end of a transcript that is read for its last assistant row.
const MAX_TAIL_BYTES: u64 = 512 * 1024;

/// The first line of the Agent call's prompt, or None when no complete `user`
/// row lies within the first `MAX_HEAD_BYTES` of the transcript.
pub(super) fn prompt_first_line(worker: &StartedWorker) -> Option<String> {
    let file = open_transcript(proven_transcript(worker)?)?;
    let mut head = BufReader::new(file.take(MAX_HEAD_BYTES));
    let mut line = Vec::new();
    loop {
        line.clear();
        head.read_until(b'\n', &mut line).ok()?;
        if !line.ends_with(b"\n") {
            return None;
        }
        let row: Value = serde_json::from_slice(&line).ok()?;
        if entry_type(&row) == Some("user") {
            let content = &row["message"]["content"];
            let text = content
                .as_str()
                .or_else(|| text_block(content.as_array()?.first()?))?;
            return Some(text.split('\n').next()?.to_owned());
        }
    }
}

/// How the worker ended, or None while it has not.
pub(super) fn worker_end(
    index: &LifecycleIndex,
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
    worker: &StartedWorker,
    now: DateTime<Utc>,
) -> Option<ClaudeEnd> {
    if worker_handed_back(worker) {
        return Some(ClaudeEnd::Returned);
    }
    if let Some(path) = proven_transcript(worker) {
        let outcome = index.claude_outcome(
            stage_id,
            loom_session_id,
            &worker.parent_session_id,
            &worker.agent_id,
            path,
        );
        let last_assistant = if outcome == WorkerOutcome::Succeeded {
            last_assistant_row(path)
        } else {
            None
        };
        if let Some(end) = recorded_end(outcome, last_assistant.as_ref()) {
            return Some(end);
        }
    }
    let bound = unpaired_start_bound(work_dir, stage_id).max(Duration::seconds(MIN_SILENCE_SECS));
    // `recently_active` follows a link: one to a changing file would hold the
    // entry open for ever, so a linked transcript counts from the start only.
    let linked = proven_transcript(worker)
        .is_some_and(|path| path.symlink_metadata().is_ok_and(|meta| meta.is_symlink()));
    if recently_active(worker, now, bound) && (!linked || now - worker.started <= bound) {
        return None;
    }
    Some(ClaudeEnd::Failed(format!(
        "no stop, no handback and no transcript growth for {} s",
        bound.num_seconds()
    )))
}

fn recorded_end(outcome: WorkerOutcome, last_assistant: Option<&Value>) -> Option<ClaudeEnd> {
    match outcome {
        WorkerOutcome::Succeeded => Some(match last_assistant.and_then(api_error_text) {
            Some(text) => ClaudeEnd::Failed(format!("ended on an API error: {text}")),
            None => ClaudeEnd::Returned,
        }),
        WorkerOutcome::Failed(reason) => Some(ClaudeEnd::Failed(reason)),
        WorkerOutcome::Cancelled(reason) => Some(ClaudeEnd::Cancelled(reason)),
        _ => None,
    }
}

fn api_error_text(row: &Value) -> Option<String> {
    if row["isApiErrorMessage"].as_bool() != Some(true) {
        return None;
    }
    let content = &row["message"]["content"];
    let text = content
        .as_str()
        .or_else(|| content.as_array()?.iter().find_map(text_block))
        .or_else(|| row["error"].as_str())
        .unwrap_or("unknown error");
    Some(single_line(text).chars().take(200).collect())
}

fn text_block(block: &Value) -> Option<&str> {
    if block_type(block) == Some("text") {
        block_text(block)
    } else {
        None
    }
}

fn open_transcript(path: &Path) -> Option<File> {
    let name = path.file_name()?.to_str()?;
    open_regular_no_follow(path.parent()?, name, libc::O_RDONLY)
        .ok()
        .flatten()
}

fn last_assistant_row(path: &Path) -> Option<Value> {
    let mut file = open_transcript(path)?;
    let start = file.metadata().ok()?.len().saturating_sub(MAX_TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_TAIL_BYTES).read_to_end(&mut bytes).ok()?;

    // Drop the leading fragment after a seek and the trailing row still being written.
    let mut tail = bytes.as_slice();
    if start != 0 {
        let first_newline = tail.iter().position(|&byte| byte == b'\n')?;
        tail = &tail[first_newline + 1..];
    }
    let last_newline = tail.iter().rposition(|&byte| byte == b'\n')?;
    tail[..last_newline]
        .rsplit(|&byte| byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .find(|row| entry_type(row) == Some("assistant"))
}

#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;
