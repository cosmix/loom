//! Bounded transcript reads for identifying open tool calls.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use anyhow::{Context, Result};
use serde_json::Value;

use super::progress::{assistant_tool_name, classify_last, entry_type, SubagentState};

/// A tool call a transcript's last turn left without a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenToolCall {
    /// The tool's name, when the `tool_use` block carries one.
    pub name: Option<String>,
}

/// The tool call open at the end of an opened transcript, from a bounded tail
/// read: the last conversation turn is an assistant `tool_use` -- the
/// [`SubagentState::ToolWait`] shape. Bookkeeping rows after it do not close
/// the call. An unreadable transcript reports nothing open.
pub(crate) fn open_tool_call(file: &mut File) -> Option<OpenToolCall> {
    let entries = read_tail_entries(file).ok()?;
    let last = entries.iter().rev().find(|row| is_message(row))?;
    (classify_last(last) == SubagentState::ToolWait).then(|| OpenToolCall {
        name: last_tool_used(std::slice::from_ref(last)),
    })
}

/// Most bytes read from the end of a transcript by `read_tail_entries`.
///
/// Deliberate limit: a final entry larger than this (a `Write` of a huge file)
/// is dropped with the partial line, so the tail then ends on the entry before
/// it. Revisit if open-tool detection misses calls that carry large inputs.
const TAIL_BYTES: u64 = 512 * 1024;

/// Parse the rows in the last `TAIL_BYTES` of an open transcript. The first
/// row of a tail that starts mid-file is cut, so it is discarded.
pub(super) fn read_tail_entries(file: &mut File) -> Result<Vec<Value>> {
    let length = file.metadata().context("inspecting transcript")?.len();
    let start = length.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start))
        .context("seeking transcript")?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES)
        .read_to_end(&mut bytes)
        .context("reading transcript tail")?;
    let whole_rows = match (start, bytes.iter().position(|byte| *byte == b'\n')) {
        (0, _) => &bytes[..],
        (_, Some(newline)) => &bytes[newline + 1..],
        (_, None) => &[],
    };
    Ok(parse_lines(&String::from_utf8_lossy(whole_rows)))
}

/// Parse every non-blank JSONL row independently, discarding malformed rows.
pub(crate) fn parse_lines(content: &str) -> Vec<Value> {
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// A conversation turn (`assistant` or `user`), as opposed to the bookkeeping
/// rows (`attachment`, `system`, `last-prompt`, ...) Claude Code interleaves.
fn is_message(entry: &Value) -> bool {
    matches!(entry_type(entry), Some("assistant" | "user"))
}

/// Return the most recent tool call even when a later user result exists.
fn last_tool_used(entries: &[Value]) -> Option<String> {
    entries
        .iter()
        .rev()
        .find_map(assistant_tool_name)
        .map(str::to_string)
}
