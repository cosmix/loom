//! Claude throttle rows read from a started worker's transcript.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use anyhow::Context;
use serde_json::Value;

use super::{classify_text, ThrottleSignal, ThrottleSource};
use crate::agent_state::progress::{block_text, block_type, message_content_blocks, timestamp};
use crate::models::stage::Implementer;
use crate::subagent_lifecycle::claude_running::proven_path;
use crate::tokens::tail::{self, Line};

/// Most bytes one call reads from a transcript.
pub const MAX_CLAUDE_READ_BYTES: u64 = 512 * 1024;

/// What one read of a worker's transcript found.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeRead {
    /// Throttle rows read, oldest first; each at its row's own timestamp.
    pub signals: Vec<ThrottleSignal>,
    /// The offset to pass to the next call for this worker.
    pub offset: u64,
}

/// The throttle rows appended to a Claude worker's transcript since `offset`.
/// `transcript`, `parent_session_id` and `agent_id` are the start row's own
/// values (`subagent_lifecycle::claude_running::StartedWorker`).
pub fn claude_rows(
    transcript: &Path,
    parent_session_id: &str,
    agent_id: &str,
    offset: u64,
) -> anyhow::Result<ClaudeRead> {
    let unchanged = ClaudeRead {
        signals: Vec::new(),
        offset,
    };
    let Some(path) = proven_path(transcript, parent_session_id, agent_id) else {
        return Ok(unchanged);
    };
    let Some(stat) = tail::stat(path) else {
        return Ok(unchanged);
    };

    let start = if stat.len < offset { 0 } else { offset };
    let end = stat.len.min(start.saturating_add(MAX_CLAUDE_READ_BYTES));
    let mut next = start;
    let mut signals = Vec::new();
    tail::read_lines(path, &mut next, end, &AtomicBool::new(false), |line| {
        if let Line::Text(line) = line {
            signals.extend(row_signal(line));
        }
    })
    .with_context(|| format!("read Claude transcript {}", path.display()))?;

    // A row larger than the window must not stall the reader. Its remaining
    // fragment will be skipped on a later read.
    if next == start && end - start == MAX_CLAUDE_READ_BYTES {
        next = end;
    }

    Ok(ClaudeRead {
        signals,
        offset: next,
    })
}

/// One transcript line as a throttle signal: an `isApiErrorMessage` row whose
/// `error` code or text names a throttle, at the row's own timestamp.
fn row_signal(line: &str) -> Option<ThrottleSignal> {
    if !line.contains("isApiErrorMessage") {
        return None;
    }
    let row = serde_json::from_str::<Value>(line).ok()?;
    if row.get("isApiErrorMessage").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let code = row.get("error").and_then(Value::as_str);
    let text = row_text(&row);
    if !classify_text(code, &text) {
        return None;
    }
    Some(ThrottleSignal {
        provider: Implementer::Claude,
        at: timestamp(&row)?,
        source: ThrottleSource::ClaudeApiError,
    })
}

/// The text of a row's `message.content`: the string itself, or its text
/// blocks joined by newlines.
fn row_text(row: &Value) -> String {
    if let Some(text) = row
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
    {
        return text.to_owned();
    }
    message_content_blocks(row)
        .into_iter()
        .filter(|block| block_type(block) == Some("text"))
        .filter_map(block_text)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
#[path = "throttle_claude_tests.rs"]
mod tests;
