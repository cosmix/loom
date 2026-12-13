//! Recognizes terminal `SubagentHandback` calls in Claude transcripts.

use std::ffi::OsStr;
use std::fs::File;
use std::path::Path;

use serde_json::Value;

use crate::fs::safe_read::open_regular_no_follow;

use super::progress::{block_type, entry_type, message_content_blocks};
use super::transcript_tail::read_tail_entries;

/// The `message` input of the last `SubagentHandback` tool_use block in
/// `entry`, if any.
pub(crate) fn handback_message(entry: &Value) -> Option<String> {
    entry
        .get("message")?
        .get("content")?
        .as_array()?
        .iter()
        .rev()
        .find(|block| is_handback_block(block))
        .and_then(|block| block.pointer("/input/message"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn is_handback_block(block: &Value) -> bool {
    block.get("type").and_then(Value::as_str) == Some("tool_use")
        && block.get("name").and_then(Value::as_str) == Some("SubagentHandback")
}

/// Whether the latest handback still marks the end of the worker's task,
/// folded one parsed row at a time in file order.
#[derive(Debug, Clone, Default)]
pub(crate) struct HandbackFold {
    terminal: Option<Handback>,
}

/// The latest handback call that no later row has overturned.
#[derive(Debug, Clone)]
struct Handback {
    id: String,
    message: Option<String>,
}

impl HandbackFold {
    pub(crate) fn observe(&mut self, row: &Value) {
        if let Some(block) = handback_call(row) {
            self.terminal = block.get("id").and_then(Value::as_str).map(|id| Handback {
                id: id.to_owned(),
                message: handback_message(row),
            });
        } else if self
            .terminal
            .as_ref()
            .is_some_and(|handback| !follows_handback(row, &handback.id))
        {
            self.terminal = None;
        }
    }

    pub(crate) fn handed_back(&self) -> bool {
        self.terminal.is_some()
    }

    /// The terminal handback's report, when it contains non-whitespace text.
    pub(crate) fn report(&self) -> Option<String> {
        self.terminal
            .as_ref()
            .and_then(|handback| handback.message.clone())
            .filter(|message| !message.trim().is_empty())
    }
}

fn folded(rows: &[Value]) -> HandbackFold {
    let mut fold = HandbackFold::default();
    rows.iter().for_each(|row| fold.observe(row));
    fold
}

/// Whether the latest handback still marks the end of the worker's task.
pub(crate) fn handed_back(rows: &[Value]) -> bool {
    folded(rows).handed_back()
}

/// The terminal handback's report, when it contains non-whitespace text.
#[cfg(test)]
pub(crate) fn handback_report(rows: &[Value]) -> Option<String> {
    folded(rows).report()
}

/// Whether the bounded transcript tail records a terminal handback. Only a
/// regular file is read, and a symlink or FIFO at `path` never blocks: the
/// daemon's loop calls this.
pub(crate) fn transcript_handed_back(path: &Path) -> bool {
    open_transcript(path)
        .and_then(|mut file| read_tail_entries(&mut file).ok())
        .is_some_and(|rows| handed_back(&rows))
}

fn open_transcript(path: &Path) -> Option<File> {
    let name = path.file_name().and_then(OsStr::to_str)?;
    open_regular_no_follow(path.parent()?, name, libc::O_RDONLY)
        .ok()
        .flatten()
}

/// The last handback block of an assistant row.
fn handback_call(row: &Value) -> Option<&Value> {
    if entry_type(row) != Some("assistant") {
        return None;
    }
    message_content_blocks(row)
        .into_iter()
        .rfind(|block| is_handback_block(block))
}

fn follows_handback(row: &Value, id: &str) -> bool {
    match entry_type(row) {
        Some("user") => {
            let blocks = message_content_blocks(row);
            !blocks.is_empty()
                && blocks.iter().all(|block| {
                    block_type(block) == Some("tool_result")
                        && block.get("tool_use_id").and_then(Value::as_str) == Some(id)
                        && block.get("is_error").and_then(Value::as_bool) != Some(true)
                })
        }
        Some("assistant") => row
            .pointer("/message/content")
            .and_then(Value::as_array)
            .is_some_and(|blocks| {
                blocks
                    .iter()
                    .all(|block| block_type(block) != Some("tool_use"))
            }),
        _ => true,
    }
}

#[cfg(test)]
#[path = "handback_tests.rs"]
mod tests;
