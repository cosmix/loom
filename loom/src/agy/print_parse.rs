//! The one-shot print protocol's two pure ends: the stdin line and the result
//! event read back from stdout.

use std::io::BufRead;

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;

use super::{AgyUsage, PrintOutcome, PrintStatus, AGY_RESULT_LINE_MAX};

/// The single stdin line that carries `prompt`: JSON escapes every quote and
/// newline, so the prompt never spans a second line.
pub fn prompt_line(prompt: &str) -> String {
    let mut line = serde_json::json!({"event": "user", "message": {"content": prompt}}).to_string();
    line.push('\n');
    line
}

/// The last `result` event of `stdout`, parsed. Lines that are not JSON, and
/// events of any other kind, are skipped.
pub fn parse_print_outcome(stdout: &[u8]) -> Result<PrintOutcome> {
    let event = stdout
        .split(|&byte| byte == b'\n')
        .filter_map(result_event)
        .next_back()
        .ok_or_else(|| anyhow!("agy printed no result event"))?;
    let result = event
        .get("result")
        .filter(|result| result.is_object())
        .context("agy's result event has no result object")?;
    let status = match result.get("status").and_then(Value::as_str) {
        Some("SUCCESS") => PrintStatus::Success,
        Some("ERROR") => PrintStatus::Error,
        Some(other) => bail!("agy reported the unknown status {other:?}"),
        None => bail!("agy's result event has no status"),
    };
    Ok(PrintOutcome {
        status,
        response: text(result, "response").unwrap_or_default(),
        usage: usage_of(result.get("usage")),
        finished_reason: text(result, "finished_reason"),
        error: text(result, "error"),
        duration_secs: result
            .get("duration_seconds")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    })
}

/// `line` as a JSON object whose `event` is `result`.
fn result_event(line: &[u8]) -> Option<Value> {
    let value: Value = serde_json::from_slice(line).ok()?;
    (value.get("event").and_then(Value::as_str) == Some("result")).then_some(value)
}

fn text(result: &Value, key: &str) -> Option<String> {
    result.get(key)?.as_str().map(str::to_owned)
}

fn usage_of(usage: Option<&Value>) -> AgyUsage {
    let count = |name: &str| {
        usage
            .and_then(|usage| usage.get(name))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    AgyUsage {
        input_tokens: count("input_tokens"),
        output_tokens: count("output_tokens"),
        thinking_tokens: count("thinking_tokens"),
        cache_read_tokens: count("cache_read_tokens"),
        total_tokens: count("total_tokens"),
    }
}

/// Reads agy's stdout line by line and keeps only the last `result` event, so
/// a long run never accumulates its step updates. No line retains more than
/// `AGY_RESULT_LINE_MAX + 1` bytes: an overlong or unterminated line is
/// dropped. Empty when no result event came.
pub fn collect_result_lines(reader: impl BufRead) -> std::io::Result<Vec<u8>> {
    collect_into(reader, &mut Vec::new(), AGY_RESULT_LINE_MAX)
}

/// [`collect_result_lines`] with the line buffer and cap given, so a test can
/// watch the buffer's capacity.
pub(super) fn collect_into(
    mut reader: impl BufRead,
    line: &mut Vec<u8>,
    max: usize,
) -> std::io::Result<Vec<u8>> {
    let mut kept = Vec::new();
    // `max + 1` so a line of exactly `max` bytes is told from a longer one.
    loop {
        let more =
            crate::process::lines::read_bounded_line(&mut reader, line, max.saturating_add(1))?;
        // At EOF the reader reports no more lines but leaves an unterminated
        // last line in the buffer; it is judged like any other.
        if line.len() <= max && result_event(line).is_some() {
            kept.clone_from(line);
        }
        if !more {
            return Ok(kept);
        }
    }
}
