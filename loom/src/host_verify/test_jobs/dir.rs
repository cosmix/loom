//! A stage's request directory as the daemon opens it, and the refusals it
//! records and answers with.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Serialize;

use super::{tests_rel, TestResult, TestState};
use crate::fs::jsonl_spool;
use crate::fs::safe_fs::{open_safely, safe_open_dirfd};
use crate::fs::safe_read::is_not_found;
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::store_fs::{create_dirs, open_root};
use crate::models::dispute::truncate_to_byte_limit;

const REFUSALS_FILE: &str = "refusals.jsonl";
const REFUSAL_MAX_BYTES: usize = 4 * 1024;
/// JSON escapes a quote and a backslash as two bytes, so a reason of this
/// size leaves room for the other fields of a [`REFUSAL_MAX_BYTES`] line.
const REASON_MAX_BYTES: usize = 1_900;

#[derive(Serialize)]
struct RefusalLine<'a> {
    at: DateTime<Utc>,
    request_id: Option<&'a str>,
    reason: String,
}

/// A handle on the request directory of `worktree`, `None` when it is absent.
/// The worker owns what lies below the repository root, so a link at any
/// component from there on is an error.
pub(crate) fn open_request_dir(repo_root: &Path, worktree: &Path) -> Result<Option<OwnedFd>> {
    let relative = worktree
        .strip_prefix(repo_root)
        .with_context(|| format!("{} is outside the repository", worktree.display()))?
        .join(TEST_REQUEST_DIR);
    let flags = libc::O_DIRECTORY | libc::O_RDONLY | libc::O_NONBLOCK;
    let opened = safe_open_dirfd(repo_root)
        .and_then(|root| open_safely(root.as_raw_fd(), &relative, flags, 0));
    match opened {
        Ok(dir) => Ok(Some(dir)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error.context(format!("cannot open {}", relative.display()))),
    }
}

/// Append a refusal to the stage's `refusals.jsonl`. A line that cannot be
/// written, a full file's included, is dropped with a warning.
pub(crate) fn record_refusal(
    work_dir: &Path,
    stage_id: &str,
    request_id: Option<&str>,
    reason: &str,
) {
    let line = RefusalLine {
        at: Utc::now(),
        request_id,
        reason: printable(reason),
    };
    if let Err(error) = append_refusal(work_dir, stage_id, &line) {
        tracing::warn!(stage = %stage_id, reason = %line.reason,
            error = %format!("{error:#}"), "could not record a test request refusal");
    }
}

fn append_refusal(work_dir: &Path, stage_id: &str, line: &RefusalLine<'_>) -> Result<()> {
    let tests = tests_rel(stage_id)?;
    create_dirs(&open_root(work_dir)?, &tests)?;
    let file = tests.join(REFUSALS_FILE);
    let relative = file.to_str().context("the refusals path is not UTF-8")?;
    jsonl_spool::append(&work_dir.canonicalize()?, relative, line, REFUSAL_MAX_BYTES)
}

/// The answer to a request that ran nothing.
pub(crate) fn refused(state: TestState, reason: &str) -> TestResult {
    TestResult {
        state,
        exit_code: None,
        started_at: None,
        finished_at: None,
        duration_ms: None,
        waited_ms: 0,
        output: String::new(),
        log: None,
        reason: Some(printable(reason)),
    }
}

/// `text` on one bounded line, its control characters escaped: a reason
/// quotes a command an agent wrote and is printed to a terminal.
pub(super) fn printable(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() {
            line.extend(character.escape_default());
        } else {
            line.push(character);
        }
    }
    truncate_to_byte_limit(&line, REASON_MAX_BYTES)
}
