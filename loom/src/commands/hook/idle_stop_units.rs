//! Stop rule for a daemon-run stage: admitted Claude units wait for the session to spawn them (CU6).

use std::ffi::OsStr;
use std::os::fd::OwnedFd;
use std::path::Path;

use anyhow::{Context, Result};

use crate::commands::hook::reviewer_model::resolve_for;
use crate::fs::safe_read::{is_not_found, read_bounded_at};
use crate::fs::safe_replace::publish_in_dir;
use crate::units::{queue, token};

/// How many times one session's stop is blocked for admitted units; counted apart from the idle-stop blocks.
pub(super) const MAX_UNIT_STOP_BLOCKS: u32 = 3;
const UNIT_MARKER_NAME: &str = ".idle-stop-units";
const MAX_UNIT_MARKER_BYTES: usize = 32;

/// The reason to block this stop, or None. Counts the block in the session's scratch directory.
pub(super) fn unit_stop_reason(
    work_dir: &Path,
    stage_id: &str,
    scratch: &OwnedFd,
) -> Option<String> {
    if !matches!(queue::load(work_dir, stage_id), Ok(Some(_))) {
        return None;
    }
    let reviewer = resolve_for(Some(work_dir), Some(stage_id)).ok();
    let lines = token::admitted_lines(work_dir, stage_id, reviewer.as_ref()).ok()?;
    if lines.is_empty() {
        return None;
    }
    let count = read_unit_count(scratch);
    if count >= MAX_UNIT_STOP_BLOCKS {
        return None;
    }
    write_marker(scratch, count + 1).ok()?;
    Some(unit_reason(stage_id, &lines))
}

fn unit_reason(stage_id: &str, lines: &[String]) -> String {
    let n = lines.len();
    let (subject_verb, them) = if n == 1 {
        ("unit waits", "it")
    } else {
        ("units wait", "them")
    };
    let joined = lines.join("\n");
    format!(
        "Stage {stage_id} runs a unit queue and {n} admitted {subject_verb} for this session \
         to spawn {them}. Spawn each exactly as listed, all in one message, in the background, \
         then run `loom subagents watch --queue`.\n{joined}"
    )
}

fn read_unit_count(scratch: &OwnedFd) -> u32 {
    match read_marker(scratch) {
        Ok(Some(count)) => count,
        Ok(None) => 0,
        Err(_) => MAX_UNIT_STOP_BLOCKS,
    }
}

fn read_marker(scratch: &OwnedFd) -> Result<Option<u32>> {
    let bytes = match read_bounded_at(scratch, Path::new(UNIT_MARKER_NAME), MAX_UNIT_MARKER_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if is_not_found(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut lines = std::str::from_utf8(&bytes)?.lines();
    let count = lines
        .next()
        .context("missing unit-stop block count")?
        .parse()?;
    anyhow::ensure!(lines.next().is_none(), "extra lines in unit-stop marker");
    Ok(Some(count))
}

fn write_marker(scratch: &OwnedFd, count: u32) -> Result<()> {
    let content = format!("{count}\n");
    publish_in_dir(
        scratch,
        OsStr::new(UNIT_MARKER_NAME),
        content.as_bytes(),
        0o600,
        false,
    )
}

#[cfg(test)]
#[path = "idle_stop_units_tests.rs"]
mod tests;
