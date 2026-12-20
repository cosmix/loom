//! The daemon's queue of chained native workers (plan Decision 7).
//!
//! A queued invocation has no supervisor and no boundary, so the daemon is the
//! only writer of its `events.jsonl` until it appends `Dequeued`. A unit is
//! dequeued once every predecessor succeeded and released ownership and its
//! stage has a free slot; it is cancelled, naming the predecessor, once one
//! ended otherwise. Units are visited oldest first, so admission order holds.
//! A cancelled unit that is itself a predecessor is seen by its successor on
//! the next pass: a cascade settles one hop per tick.
//!
//! A unit starts at most once. One dequeued but not started before a daemon
//! death has no claim: a restarted daemon may still start it within the claim
//! grace, and recovery settles it Unknown once it has been startable for longer,
//! so its successors are cancelled, never left queued.

use std::path::{Path, PathBuf};

use crate::native_worker::index;
use crate::native_worker::model::{
    NativeEvent, NativeUnitState, Outcome, Ownership, Phase, MAX_ACTIVE_PER_STAGE,
};
use crate::native_worker::store::{self, EventLog, StoreError};

use super::recover::{read_claim, tombstone};

/// Why a daemon stop ends the units it never started.
pub(super) const DAEMON_STOP_REASON: &str = "daemon stopped while the unit was queued";

/// A queued invocation whose `Dequeued` record was just appended.
pub(super) struct Dequeued {
    pub(super) invocation_id: String,
    pub(super) dir: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Wait,
    Ready,
    Cancel(String),
}

/// Cancels or dequeues the queued units of every stage; returns the ones to spawn now.
pub(super) fn advance_queues(work_dir: &Path) -> Vec<Dequeued> {
    let mut ready = Vec::new();
    for stage_id in index::stages(work_dir) {
        // A stage with an unreadable record is skipped; the recovery pass warns.
        let Ok(units) = index::stage_units(work_dir, &stage_id)
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        advance_stage(work_dir, &stage_id, &units, &mut ready);
    }
    ready
}

fn advance_stage(
    work_dir: &Path,
    stage_id: &str,
    units: &[NativeUnitState],
    ready: &mut Vec<Dequeued>,
) {
    let mut active = units
        .iter()
        .filter(|unit| !matches!(unit.phase, Phase::Terminal | Phase::Queued))
        .count();
    for unit in oldest_queued(units) {
        let invocation_id = &unit.manifest.invocation_id;
        let dir = store::invocation_dir(work_dir, stage_id, invocation_id);
        let verdict = match store::read_cancel(&dir) {
            Ok(Some(request)) => {
                Verdict::Cancel(format!("cancelled while queued: {}", request.reason))
            }
            Ok(None) => verdict(unit, units),
            Err(error) => {
                tracing::warn!(%invocation_id, %error, "cannot read a queued unit's cancel request");
                continue;
            }
        };
        match verdict {
            Verdict::Cancel(reason) => {
                settle_queued(&dir, &reason);
            }
            // A daemon stop died mid-settlement: no supervisor can claim this unit.
            Verdict::Ready if tombstoned(&dir) => {
                settle_queued(&dir, DAEMON_STOP_REASON);
            }
            Verdict::Ready if active < MAX_ACTIVE_PER_STAGE => {
                if let Err(error) = append(&dir, NativeEvent::Dequeued) {
                    tracing::warn!(%invocation_id, %error, "cannot dequeue a native worker");
                    continue;
                }
                active += 1;
                let invocation_id = invocation_id.clone();
                ready.push(Dequeued { invocation_id, dir });
            }
            Verdict::Ready | Verdict::Wait => {}
        }
    }
}

/// The queued units of `units` (newest first), oldest first.
fn oldest_queued(units: &[NativeUnitState]) -> Vec<&NativeUnitState> {
    let mut queued: Vec<_> = units
        .iter()
        .filter(|unit| unit.phase == Phase::Queued)
        .collect();
    queued.sort_by(|a, b| {
        a.manifest
            .created_at
            .cmp(&b.manifest.created_at)
            .then_with(|| a.manifest.invocation_id.cmp(&b.manifest.invocation_id))
    });
    queued
}

/// Settles every queued unit Cancelled with `reason`; returns their invocation ids.
pub(super) fn cancel_queued(work_dir: &Path, reason: &str) -> Vec<String> {
    let mut cancelled = Vec::new();
    for stage_id in index::stages(work_dir) {
        for unit in index::stage_units(work_dir, &stage_id)
            .into_iter()
            .flatten()
        {
            if unit.phase != Phase::Queued {
                continue;
            }
            let invocation_id = unit.manifest.invocation_id;
            let dir = store::invocation_dir(work_dir, &stage_id, &invocation_id);
            if settle_queued(&dir, reason) {
                cancelled.push(invocation_id);
            }
        }
    }
    cancelled
}

/// What `unit`'s predecessors, found among `units` by invocation id, allow. The
/// first offending predecessor in `after` order is named.
fn verdict(unit: &NativeUnitState, units: &[NativeUnitState]) -> Verdict {
    let mut ready = true;
    for predecessor in &unit.after {
        let named = format!(
            "predecessor {} ({})",
            predecessor.provider.selector(&predecessor.unit_id),
            predecessor.invocation_id
        );
        let found = units
            .iter()
            .find(|state| state.manifest.invocation_id == predecessor.invocation_id);
        let Some(state) = found else {
            return Verdict::Cancel(format!("{named} has no record in this stage"));
        };
        match (state.phase, state.outcome) {
            (Phase::Terminal, Some(Outcome::Succeeded)) => match state.ownership {
                Ownership::Released => {}
                Ownership::Held => ready = false,
                Ownership::Unverified => {
                    return Verdict::Cancel(format!(
                        "{named} succeeded but its processes were not proven stopped"
                    ));
                }
            },
            (Phase::Terminal, outcome) => {
                let outcome = outcome.map_or("unknown", Outcome::label);
                let reason = state
                    .outcome_reason
                    .as_deref()
                    .unwrap_or("no reason recorded");
                return Verdict::Cancel(format!("{named} ended {outcome}: {reason}"));
            }
            _ => ready = false,
        }
    }
    if ready {
        Verdict::Ready
    } else {
        Verdict::Wait
    }
}

/// Ends a queued unit that never started: a tombstone first, so no supervisor
/// can claim it afterwards, then `Terminal { Cancelled }` and an unconditional
/// release (no boundary ever existed). False when nothing was settled. A
/// tombstone left by an earlier attempt whose append failed is reused: no
/// supervisor is ever spawned for a queued record, so a pid-0 claim is ours.
fn settle_queued(dir: &Path, reason: &str) -> bool {
    if !tombstone(dir) && !tombstoned(dir) {
        tracing::warn!(dir = %dir.display(), "cannot settle a queued native worker: supervisor.json exists or cannot be created");
        return false;
    }
    let settled = EventLog::open(dir).and_then(|mut log| {
        log.append(NativeEvent::Terminal {
            outcome: Outcome::Cancelled,
            reason: reason.to_string(),
        })?;
        log.append(NativeEvent::OwnershipReleased {
            by: "daemon".to_string(),
        })
    });
    match settled {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(dir = %dir.display(), %error, "cannot settle a queued native worker");
            false
        }
    }
}

/// Whether `supervisor.json` is a daemon tombstone.
fn tombstoned(dir: &Path) -> bool {
    matches!(read_claim(dir), Ok(Some(claim)) if claim.pid == 0)
}

fn append(dir: &Path, event: NativeEvent) -> Result<(), StoreError> {
    EventLog::open(dir)?.append(event).map(|_| ())
}

#[cfg(test)]
#[path = "runner_chain_tests.rs"]
mod tests;
