use std::fmt::Write as _;
use std::path::Path;

use crate::fs::safe_read::read_tail;
use crate::native_worker::model::{NativeChild, NativeUnitState};
use crate::native_worker::store;
use crate::native_worker::supervisor::CAPPED_MARKER;

/// Bytes read from the end of `provider.log` when checking for the cap marker.
const LOG_TAIL_BYTES: u64 = 256;

/// The `children:` line of `loom subagents status` and `result`; `None` without children.
pub fn children_line(children: &[NativeChild]) -> Option<String> {
    if children.is_empty() {
        return None;
    }
    let items: Vec<String> = children.iter().map(format_child).collect();
    Some(format!("children: {}", items.join(", ")))
}

fn format_child(child: &NativeChild) -> String {
    let status = if child.live {
        "live"
    } else if child.ended {
        "ended"
    } else {
        "stopped"
    };
    match child.title.as_deref().filter(|title| !title.is_empty()) {
        Some(title) => format!("{} ({title}) {status}", child.id),
        None => format!("{} {status}", child.id),
    }
}

/// NS5: the family section of the unit's review brief; `None` for a unit
/// whose children never ran. `changed`: the unit's files that changed;
/// `work_dir`: where the invocation's `provider.log` is read for the cap marker.
pub fn family_record(
    work_dir: &Path,
    state: &NativeUnitState,
    changed: &[String],
) -> Option<String> {
    if state.children.is_empty() {
        return None;
    }
    let mut out = String::new();
    let _ = writeln!(out, "## Subagents of this unit");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "The worker started {} subagent(s) of its own; they wrote in this unit's worktree, so every changed file below may hold their work.",
        state.children.len()
    );
    let _ = writeln!(out);
    for child in &state.children {
        let asked = child
            .title
            .as_deref()
            .filter(|title| !title.is_empty())
            .unwrap_or("what it was asked was not reported");
        let _ = writeln!(out, "- {}: {asked}", child.id);
    }
    let _ = writeln!(out);
    let files = if changed.is_empty() {
        "none".to_owned()
    } else {
        changed.join(", ")
    };
    let _ = writeln!(out, "Files of this unit that changed: {files}.");
    write_incomplete(&mut out, work_dir, state);
    Some(out)
}

/// Says which parts of the family's work the record cannot vouch for.
fn write_incomplete(out: &mut String, work_dir: &Path, state: &NativeUnitState) {
    let unended: Vec<&str> = state
        .children
        .iter()
        .filter(|child| !child.ended)
        .map(|child| child.id.as_str())
        .collect();
    if !unended.is_empty() {
        let _ = writeln!(
            out,
            "Incomplete: the provider's stream reported no end for {}.",
            unended.join(", ")
        );
    }
    if log_is_capped(work_dir, state) {
        let _ = writeln!(
            out,
            "Incomplete: the provider log reached its cap; the stream after it was not kept for inspection."
        );
    }
}

fn log_is_capped(work_dir: &Path, state: &NativeUnitState) -> bool {
    let dir = store::invocation_dir(
        work_dir,
        &state.manifest.stage_id,
        &state.manifest.invocation_id,
    );
    let Ok(bytes) = read_tail(&dir, Path::new("provider.log"), LOG_TAIL_BYTES) else {
        return false;
    };
    let trimmed = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
    let trimmed = trimmed.strip_suffix(b"\r").unwrap_or(trimmed);
    trimmed.ends_with(CAPPED_MARKER.as_bytes())
}

#[cfg(test)]
#[path = "index_children_tests.rs"]
mod tests;
