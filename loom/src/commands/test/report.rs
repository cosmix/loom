//! Render a `loom test` answer to output text and process exit code.

use chrono::{DateTime, Utc};

use super::wait::Answer;
use crate::host_verify::test_jobs::{TestResult, TestState};

const EXIT_TIMEOUT: i32 = 124;
const EXIT_REFUSED_OR_CANCELLED: i32 = 125;
const EXIT_PENDING: i32 = 75;
/// The process exit for a command that ended and returned no code, as one a signal ended does.
const EXIT_WITHOUT_CODE: i32 = 1;
const RESUMES: &str = "Run the same command again to keep waiting for this job.";

/// Render `answer` into `(stdout_text, exit_code)`. Never exits 0 unless the
/// command itself exited 0.
pub(crate) fn render(answer: &Answer) -> (String, i32) {
    match answer {
        Answer::Pending { id, note } => render_pending(id, note.as_deref()),
        Answer::Ended {
            id,
            result,
            requested_at,
            log,
        } => render_ended(id, result, *requested_at, log.as_deref()),
    }
}

fn render_pending(id: &str, note: Option<&str>) -> (String, i32) {
    pending_lines(id, RESUMES.to_string(), note)
}

/// The pending answer of a call whose marker was not written: the next run cannot find this job.
pub(crate) fn render_unsaved(id: &str, note: Option<&str>, error: &anyhow::Error) -> (String, i32) {
    let next = format!(
        "This call could not save its marker ({error:#}), so the same command run again \
         starts a new job."
    );
    pending_lines(id, next, note)
}

fn pending_lines(id: &str, next: String, note: Option<&str>) -> (String, i32) {
    let mut lines = vec![format!("Test job: pending ({id})"), next];
    if let Some(note) = note.filter(|text| !text.is_empty()) {
        lines.push(note.to_string());
    }
    (lines.join("\n"), EXIT_PENDING)
}

fn render_ended(
    id: &str,
    result: &TestResult,
    requested_at: Option<DateTime<Utc>>,
    log: Option<&str>,
) -> (String, i32) {
    let Some((first_line, exit_code)) = ended_header(result) else {
        return render_pending(id, None);
    };
    let mut lines = vec![first_line];
    if let Some(ts) = requested_at {
        lines.push(format!(
            "Requested at {} UTC by an earlier call; \
             a file changed since then is not in this result.",
            ts.format("%H:%M:%S")
        ));
    }
    if result.waited_ms >= 1000 {
        lines.push(format!(
            "Waited {} s for a check slot.",
            result.waited_ms / 1000
        ));
    }
    if !result.output.is_empty() {
        let trimmed = result.output.strip_suffix('\n').unwrap_or(&result.output);
        lines.push(trimmed.to_string());
    }
    if let Some(log_line) = log.filter(|text| !text.is_empty()) {
        lines.push(log_line.to_string());
    }
    (lines.join("\n"), exit_code)
}

fn ended_header(result: &TestResult) -> Option<(String, i32)> {
    match result.state {
        TestState::Queued | TestState::Running => None,
        TestState::Exited => Some(match result.exit_code {
            Some(raw) => (format!("Test job: exited {raw}"), non_zero_safe_exit(raw)),
            None => (
                "Test job: exited without an exit code".to_string(),
                EXIT_WITHOUT_CODE,
            ),
        }),
        TestState::TimedOut => {
            let secs = (result.duration_ms.unwrap_or(0) / 1000).max(1);
            Some((format!("Test job: timed out after {secs} s"), EXIT_TIMEOUT))
        }
        TestState::Refused => {
            let reason = reason_or(result.reason.as_deref(), "request refused");
            Some((
                format!("Test job: refused: {reason}"),
                EXIT_REFUSED_OR_CANCELLED,
            ))
        }
        TestState::Cancelled => {
            let reason = reason_or(result.reason.as_deref(), "job cancelled");
            Some((
                format!("Test job: cancelled: {reason}"),
                EXIT_REFUSED_OR_CANCELLED,
            ))
        }
    }
}

fn reason_or<'a>(reason: Option<&'a str>, fallback: &'a str) -> &'a str {
    reason.filter(|text| !text.is_empty()).unwrap_or(fallback)
}

/// Ensure a non-zero command exit code never maps to process exit code 0
/// (e.g. multiples of 256 truncate to 0 in Unix wait status).
fn non_zero_safe_exit(code: i32) -> i32 {
    if code == 0 {
        0
    } else if (code & 0xff) == 0 {
        1
    } else {
        code
    }
}
