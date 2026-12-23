use crate::models::stage::units::UnitSpec;
use crate::units::admission::BACKOFF_HOLD_SECS;
use crate::units::queue::{AttemptEnd, QueueEntry, UnitKind, UnitQueue, UnitState, Verdict};
use chrono::{DateTime, Duration, Utc};
use std::collections::HashSet;
/// DP1: apply the session's holds to plan entries.
pub fn apply_held(queue: &mut UnitQueue, held: &HashSet<String>) {
    for entry in &mut queue.units {
        if matches!(entry.kind, UnitKind::Implement | UnitKind::Lead) {
            entry.held = held.contains(&entry.id);
        }
    }
}
/// DP1: propagate effective ownership without losing takeover paths.
pub fn apply_owns(queue: &mut UnitQueue, units: &[UnitSpec]) {
    for entry in &mut queue.units {
        if !entry.is_writer() {
            continue;
        }
        let Some(unit) = units.iter().find(|unit| unit.id == entry.id) else {
            continue;
        };
        if entry.kind == UnitKind::Implement || (entry.kind == UnitKind::Lead && entry.open_design)
        {
            entry.owns.clone_from(&unit.owns);
        } else {
            for path in &unit.owns {
                if !entry.owns.contains(path) {
                    entry.owns.push(path.clone());
                }
            }
        }
    }
}
/// DP1: waiting, unheld entries whose dependencies passed.
pub fn ready_waiting(queue: &UnitQueue) -> Vec<usize> {
    queue
        .units
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            entry.state == UnitState::Waiting
                && !entry.held
                && entry.after.iter().all(|id| {
                    queue
                        .units
                        .iter()
                        .any(|other| other.id == *id && other.verdict == Some(Verdict::Passed))
                })
        })
        .map(|(index, _)| index)
        .collect()
}
/// AD1: retry hold after a throttle.
pub fn retry_not_before(entry: &QueueEntry) -> Option<DateTime<Utc>> {
    if entry.state != UnitState::Waiting {
        return None;
    }
    let last = entry.attempts.last()?;
    (last.end == AttemptEnd::Throttled).then(|| {
        last.ended_at + Duration::seconds(BACKOFF_HOLD_SECS * i64::from(entry.same_rung_requeues))
    })
}
/// DP1: all writers passed and no review remains out.
pub fn is_drained(queue: &UnitQueue) -> bool {
    queue.unscoped_review_queued
        && queue.units.iter().all(|entry| {
            if entry.is_writer() {
                entry.verdict == Some(Verdict::Passed)
            } else {
                entry.state == UnitState::Ended
            }
        })
}
/// DP1: maintain the drain timestamp.
pub fn note_drained(queue: &mut UnitQueue, now: DateTime<Utc>) {
    if is_drained(queue) {
        queue.drained_at.get_or_insert(now);
    } else {
        queue.drained_at = None;
    }
}
/// DP1: an exhausted or undecided writer needs a session decision.
pub fn exhausted_writer(queue: &UnitQueue) -> bool {
    queue.units.iter().any(|entry| {
        entry.is_writer() && matches!(entry.verdict, Some(Verdict::Exhausted | Verdict::Undecided))
    })
}
#[cfg(test)]
#[path = "ready_tests.rs"]
mod tests;
