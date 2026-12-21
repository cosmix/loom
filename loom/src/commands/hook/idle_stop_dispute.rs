//! Dispute-wait decision for the Stop hook.

use std::ffi::OsStr;
use std::os::fd::OwnedFd;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde_json::json;

use crate::fs::safe_read::{is_not_found, read_bounded_at};
use crate::fs::safe_replace::publish_in_dir;
use crate::fs::session_files::load_session_exact;
use crate::fs::verdict_wait_lease::{probe, LeaseProbe};
use crate::models::session::SessionType;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::unapplied_dispute_count;

/// How many times one session is told to wait for its dispute instead of stopping.
pub(crate) const MAX_DISPUTE_WAIT_BLOCKS: u32 = 20;
const DISPUTE_MARKER_NAME: &str = ".dispute-stop";
const MAX_MARKER_BYTES: usize = 256;

/// What the session waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Awaiting {
    Filing,
    Verdict,
    Completion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisputeStopFacts {
    pub awaiting: Awaiting,
    /// A verdict wait of this session holds the lease.
    pub wait_running: bool,
    pub children_quiet: Option<bool>,
    pub worked_since_last_block: bool,
    pub blocks_so_far: u32,
}

/// The reason to block with, or None to let the session stop.
pub(crate) fn decide_dispute(stage_id: &str, facts: &DisputeStopFacts) -> Option<String> {
    if facts.wait_running
        || facts.children_quiet != Some(true)
        || !facts.worked_since_last_block
        || facts.blocks_so_far >= MAX_DISPUTE_WAIT_BLOCKS
    {
        return None;
    }

    let what = match facts.awaiting {
        Awaiting::Filing => "has a dispute filing on its way to the daemon",
        Awaiting::Verdict => "has a dispute the adjudicator has not ruled on",
        Awaiting::Completion => "is held while the daemon runs its completion",
    };
    Some(format!(
        "Stage {stage_id} {what}, and this session waits for it. Do not end your turn: run \
         `loom stage verdict {stage_id} --wait 540` in the foreground, with a shell-call timeout \
         longer than 540 s, again while it prints `pending`, and continue with what it prints. \
         A session that ends its turn here is retired, and the stage goes to a fresh session."
    ))
}

/// What the stage asks of this session: None when it waits for no
/// dispute outcome, so the idle decision applies.
pub(super) fn awaiting(
    work_dir: &Path,
    scratch: &Path,
    stage: &Stage,
    session_id: &str,
) -> Option<Awaiting> {
    if stage.session.as_deref() != Some(session_id) {
        return None;
    }
    match stage.status {
        StageStatus::NeedsAdjudication if unapplied_dispute_count(work_dir, stage) > 0 => {
            Some(Awaiting::Verdict)
        }
        StageStatus::NeedsAdjudication => Some(Awaiting::Completion),
        StageStatus::Executing
            if crate::commands::stage::has_filing_in_flight(
                work_dir, scratch, &stage.id, session_id,
            ) =>
        {
            Some(Awaiting::Filing)
        }
        _ => None,
    }
}

/// The dispute decision for this stop: None when the stage asks this
/// session for no dispute outcome (the idle decision then runs), Some(None)
/// to let the session stop, Some(Some(json)) to block. The caller holds the
/// scratch-directory lock and has checked that the heartbeat names this
/// session and stage.
pub(super) fn dispute_block(
    work_dir: &Path,
    scratch: &Path,
    scratch_fd: &OwnedFd,
    stage: &Stage,
    session_id: &str,
    heartbeat_at: DateTime<Utc>,
    children_quiet: Option<bool>,
) -> Option<Option<String>> {
    let awaiting = awaiting(work_dir, scratch, stage, session_id)?;
    let session = load_session_exact(work_dir, session_id).ok()??;
    if !matches!(
        session.session_type,
        SessionType::Stage | SessionType::Knowledge
    ) {
        return None;
    }

    let (blocks_so_far, worked_since_last_block) = marker_facts(scratch_fd, heartbeat_at);
    let facts = DisputeStopFacts {
        awaiting,
        wait_running: probe(scratch, &stage.id, session_id) == LeaseProbe::Held,
        children_quiet,
        worked_since_last_block,
        blocks_so_far,
    };
    let Some(reason) = decide_dispute(&stage.id, &facts) else {
        return Some(None);
    };
    if write_marker(scratch_fd, blocks_so_far + 1, heartbeat_at).is_err() {
        return Some(None);
    }
    Some(Some(
        json!({"decision": "block", "reason": reason}).to_string(),
    ))
}

fn read_marker(scratch: &OwnedFd) -> Result<Option<(u32, DateTime<Utc>)>> {
    let bytes = match read_bounded_at(scratch, Path::new(DISPUTE_MARKER_NAME), MAX_MARKER_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if is_not_found(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut lines = std::str::from_utf8(&bytes)?.lines();
    let count = lines
        .next()
        .context("missing dispute-stop block count")?
        .parse()?;
    let timestamp = lines
        .next()
        .context("missing dispute-stop timestamp")?
        .parse()?;
    anyhow::ensure!(lines.next().is_none(), "extra lines in dispute-stop marker");
    Ok(Some((count, timestamp)))
}

/// Block count and whether the heartbeat moved since the last dispute block.
/// A missing marker is fresh; an unreadable or malformed one counts as spent.
fn marker_facts(scratch: &OwnedFd, timestamp: DateTime<Utc>) -> (u32, bool) {
    match read_marker(scratch) {
        Ok(None) => (0, true),
        Ok(Some((count, recorded))) => (count, recorded != timestamp),
        Err(_) => (MAX_DISPUTE_WAIT_BLOCKS, false),
    }
}

fn write_marker(scratch: &OwnedFd, count: u32, timestamp: DateTime<Utc>) -> Result<()> {
    let content = format!("{count}\n{}\n", timestamp.to_rfc3339());
    publish_in_dir(
        scratch,
        OsStr::new(DISPUTE_MARKER_NAME),
        content.as_bytes(),
        0o600,
        false,
    )
}

#[cfg(test)]
#[path = "idle_stop_dispute_tests.rs"]
mod tests;
