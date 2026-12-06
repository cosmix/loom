//! JSONL-entry parsing and structural liveness classification for `classify`.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::agent_state::progress::{block_text, block_type, entry_type, message_content_blocks};
use crate::agent_state::transcript_tail::parse_lines;

/// Read bytes so a torn UTF-8 tail becomes a single skipped JSONL row rather
/// than making the whole transcript unreadable.
pub(super) fn read_entries(path: &Path) -> Result<Vec<Value>> {
    let bytes = fs::read(path)
        .with_context(|| format!("reading subagent transcript {}", path.display()))?;
    Ok(parse_lines(&String::from_utf8_lossy(&bytes)))
}

pub(crate) fn is_assistant(entry: &Value) -> bool {
    entry_type(entry) == Some("assistant")
}

pub(crate) fn text_blocks(entry: &Value) -> Vec<&str> {
    message_content_blocks(entry)
        .into_iter()
        .filter(|block| block_type(block) == Some("text"))
        .filter_map(block_text)
        .collect()
}
