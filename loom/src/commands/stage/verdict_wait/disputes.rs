//! Dispute round handling for the verdict wait.

use std::os::fd::OwnedFd;
use std::time::Duration;

use anyhow::Result;

use super::filings::{FilingCheck, RecordedRefusal};
use super::round::Round;
use super::{load, refusals, refused_filing, report, WaitOutcome, WaitRequest};
use crate::fs::dispute_lock::lock_stage_dispute_dir_for_session;
use crate::models::dispute::{applied_marker, dispute_dir, request_file};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::{dispute_ids, is_closed, unapplied_dispute_count};

/// Disputes of the stage that are filed, not closed, not applied and not left
/// by a `crashed` filing.
pub(super) fn open_dispute_ids(request: &WaitRequest<'_>, crashed: &[u32]) -> Vec<u32> {
    let root = request.work_dir.join("disputes");
    let stage_id = request.stage_id;
    dispute_ids(&root.join(stage_id))
        .into_iter()
        .filter(|id| {
            !crashed.contains(id)
                && request_file(&root, stage_id, *id).exists()
                && !is_closed(&dispute_dir(&root, stage_id, *id))
                && !applied_marker(&root, stage_id, *id).exists()
        })
        .collect()
}

/// The open requests of an `Executing` stage that a crashed filing left. A
/// filing holds the stage dispute lock across its request write and the stage
/// write that names the request, so under that lock a request the stage does
/// not name is no filing in flight. The daemon settles such a request only
/// under adjudication. Empty when the lock stays held for `handshake`: a
/// filing in flight then cannot be told from a crash.
pub(super) fn crashed_filings(request: &WaitRequest<'_>, handshake: Duration) -> Result<Vec<u32>> {
    let unnamed = |stage: &Stage| -> Vec<u32> {
        if stage.status != StageStatus::Executing {
            return Vec::new();
        }
        let receipts = &stage.tally.request_receipts;
        open_dispute_ids(request, &[])
            .into_iter()
            .filter(|id| !receipts.values().any(|named| named == id))
            .collect()
    };
    if unnamed(&load(request)?).is_empty() {
        return Ok(Vec::new());
    }
    let Ok(Some(_lock)) = dispute_lock(request, handshake) else {
        return Ok(Vec::new());
    };
    Ok(unnamed(&load(request)?))
}

/// The stage dispute lock within `handshake`; `None` when no filing ever
/// created its file, so nothing can hold it.
pub(super) fn dispute_lock(
    request: &WaitRequest<'_>,
    handshake: Duration,
) -> Result<Option<OwnedFd>> {
    let stage_dir = request.work_dir.join("disputes").join(request.stage_id);
    if std::fs::symlink_metadata(stage_dir.join(".lock")).is_err() {
        return Ok(None);
    }
    lock_stage_dispute_dir_for_session(&stage_dir, handshake).map(Some)
}

/// The refusal for a session with nothing to wait for.
pub(super) fn no_open_dispute_report(request: &WaitRequest<'_>, crashed: &[u32]) -> String {
    let refused = refused_filing::latest_refused(request.work_dir, request.session_id);
    report::no_open_dispute(request.stage_id, crashed, refused.as_ref())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn early_refusal(
    request: &WaitRequest<'_>,
    round: &Round,
    stage: &Stage,
    crashed: &[u32],
    check: &FilingCheck,
    had_round_file: bool,
    filings_changed: bool,
) -> Result<Option<String>> {
    if !round.is_empty() || !check.in_flight.is_empty() || stage.status != StageStatus::Executing {
        return Ok(None);
    }
    if !check.refused.is_empty() || filings_changed {
        round.save()?;
    }
    Ok(Some(if !check.refused.is_empty() {
        refusals::refused_filings(request.stage_id, &check.refused)
    } else if had_round_file {
        report::no_open_dispute(request.stage_id, crashed, None)
    } else {
        no_open_dispute_report(request, crashed)
    }))
}

pub(super) fn is_held_completion(request: &WaitRequest<'_>) -> Result<bool> {
    let stage = load(request)?;
    Ok(stage.status == StageStatus::NeedsAdjudication
        && stage.session.as_deref() == Some(request.session_id)
        && unapplied_dispute_count(request.work_dir, &stage) == 0)
}

pub(super) fn with_refusals(outcome: WaitOutcome, refused: &[RecordedRefusal]) -> WaitOutcome {
    if refused.is_empty() {
        return outcome;
    }
    let section = refusals::refusal_section(refused);
    let section = section.trim_end();
    if section.is_empty() {
        return outcome;
    }
    let append = |mut text: String| {
        if !text.ends_with('\n') && !section.starts_with('\n') {
            text.push('\n');
        }
        text.push_str(section);
        text
    };
    match outcome {
        WaitOutcome::Resumed(text) => WaitOutcome::Resumed(append(text)),
        WaitOutcome::Pending(text) => WaitOutcome::Pending(append(text)),
        WaitOutcome::Busy(text) => WaitOutcome::Busy(append(text)),
        WaitOutcome::Retired(text) => WaitOutcome::Retired(append(text)),
        WaitOutcome::Refused(text) => WaitOutcome::Refused(text),
    }
}
