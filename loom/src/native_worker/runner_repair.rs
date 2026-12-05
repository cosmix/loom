//! Repair of torn journal tails for records whose supervisor is proven gone.

use std::collections::HashSet;
use std::path::Path;

use chrono::Utc;

use crate::native_worker::model::{NativeUnitState, Phase, MAX_RECORD_BYTES};
use crate::native_worker::store::StoreError;
use crate::native_worker::store_io::read_regular;
use crate::native_worker::{index, store};

use super::{read_claim, supervisor_gone, tombstone, Notes, WarnKind, Warning, CLAIM_GRACE};

/// Reclaims the unterminated last line of every record in the stage that no
/// process can append to any more, by the same proof `decide` uses. True when any
/// record was repaired, so the caller reloads the stage. A held record, one whose
/// journal has no torn tail, and one whose supervisor may still run are not touched:
/// the proof can write a tombstone, and a live supervisor could append while the
/// file is truncated.
pub(super) fn repair_lost_tails(
    work_dir: &Path,
    stage_id: &str,
    held: &HashSet<String>,
    found: &mut Vec<Warning>,
) -> bool {
    let mut repaired = false;
    for entry in index::list_invocations(&store::stage_dir(work_dir, stage_id)) {
        let Ok(entry) = entry else { continue };
        let dir = entry.path();
        let invocation_id = entry.file_name().to_string_lossy().into_owned();
        if held.contains(&invocation_id) || !store::has_torn_tail(&dir) {
            continue;
        }
        let mut notes = Notes::new();
        let gone = no_writer_remains(&dir, &mut notes);
        found.extend(
            notes
                .into_iter()
                .map(|(kind, detail)| Warning::new(stage_id, Some(&invocation_id), kind, detail)),
        );
        if !gone {
            continue;
        }
        match store::repair_torn_tail(&dir) {
            Ok(true) => {
                repaired = true;
                tracing::warn!(stage_id, %invocation_id,
                    "dropped an unterminated events.jsonl line into events.jsonl.torn-*");
            }
            Ok(false) => {}
            Err(error) => found.push(Warning::new(
                stage_id,
                Some(&invocation_id),
                WarnKind::CannotSettle,
                format!("{error:#}"),
            )),
        }
    }
    repaired
}

/// Whether no process can append to the record any more, by the proof `decide`
/// uses, judged on the folded state of the journal's terminated lines. A queued
/// record has no supervisor and only the daemon running this pass writes it, so
/// its torn tail is dropped without a tombstone. A record with no claim is gone
/// once it has been startable for `CLAIM_GRACE` (counted from the folded
/// `startable_since`, which a `Dequeued` resets) and the daemon tombstones it.
fn no_writer_remains(dir: &Path, notes: &mut Notes) -> bool {
    let state = match terminated_lines_state(dir) {
        Ok(state) => state,
        Err(error) => {
            notes.push((WarnKind::CannotSettle, error.to_string()));
            return false;
        }
    };
    if state.phase == Phase::Queued {
        return true;
    }
    match read_claim(dir) {
        Ok(Some(claim)) if claim.pid <= 0 => true,
        Ok(Some(claim)) => supervisor_gone(dir, &claim, notes),
        Ok(None) => {
            let age = Utc::now().signed_duration_since(state.startable_since);
            age.to_std().is_ok_and(|age| age >= CLAIM_GRACE) && tombstone(dir)
        }
        Err(_) => false,
    }
}

/// The record folded from every terminated line of its journal, ignoring an
/// unterminated last one.
fn terminated_lines_state(dir: &Path) -> Result<NativeUnitState, StoreError> {
    let manifest = store::read_manifest(dir)?;
    let bytes = read_regular(dir, "events.jsonl", MAX_RECORD_BYTES)?
        .ok_or_else(|| StoreError::Corrupt("events.jsonl is missing".into()))?;
    let cut = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |i| i + 1);
    let kept = std::str::from_utf8(&bytes[..cut])
        .map_err(|error| StoreError::Corrupt(format!("events.jsonl: {error}")))?;
    Ok(index::fold(manifest, &store::parse_events(kept)?))
}

#[cfg(test)]
#[path = "runner_repair_tests.rs"]
mod tests;
