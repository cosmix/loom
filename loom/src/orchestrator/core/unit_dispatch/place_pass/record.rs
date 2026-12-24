//! What a placement writes on the queue's entries, as pure functions.

use chrono::{DateTime, Utc};

use crate::models::stage::units::Lane;
use crate::models::stage::Implementer;
use crate::units::decide::fill::set_lane;
use crate::units::efforts::LaneEfforts;
use crate::units::queue::{QueueEntry, StartRefusal, UnitKind, UnitQueue, UnitState, Worker};
use crate::units::waits::ShiftReason;

/// What the placement decided for one waiting entry.
pub(super) enum Decision {
    Admit {
        lane: Lane,
        shift: Option<ShiftReason>,
    },
    /// It begins to wait for room on this tick.
    Wait,
}

/// A start the saved queue records.
pub(super) struct Start {
    /// The entry as the queue holds it now, `Admitted`.
    pub(super) entry: QueueEntry,
    /// The entry a refused start goes back to.
    pub(super) before: QueueEntry,
    pub(super) shift: Option<ShiftReason>,
}

/// Records the decisions of entries that still wait; returns the starts to carry
/// out once the queue is saved.
pub(super) fn record(
    queue: &mut UnitQueue,
    decisions: Vec<(String, Decision)>,
    now: DateTime<Utc>,
    efforts: &LaneEfforts,
) -> Vec<Start> {
    let mut starts = Vec::new();
    for (unit_id, decision) in decisions {
        let mut waiting = queue.units.iter_mut();
        let Some(entry) =
            waiting.find(|entry| entry.id == unit_id && entry.state == UnitState::Waiting)
        else {
            continue;
        };
        match decision {
            Decision::Wait => {
                entry.ready_since.get_or_insert(now);
            }
            Decision::Admit { lane, shift } => {
                let before = entry.clone();
                if lane != entry.lane && entry.kind == UnitKind::Implement {
                    set_lane(entry, lane, efforts);
                }
                // The lane efforts may have changed since the entry was queued.
                if let Some(effort) = efforts.for_entry(entry) {
                    entry.effort = Some(effort.to_owned());
                }
                entry.refused = None;
                entry.state = UnitState::Admitted;
                if entry.lane.provider() != Implementer::Claude {
                    entry.started_at = Some(now);
                }
                starts.push(Start {
                    entry: entry.clone(),
                    before,
                    shift,
                });
            }
        }
    }
    starts
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;

/// The start of an entry an earlier tick left `Admitted`.
pub(super) fn unfinished(entry: &QueueEntry) -> Start {
    Start {
        entry: entry.clone(),
        before: QueueEntry {
            state: UnitState::Waiting,
            started_at: None,
            ..entry.clone()
        },
        shift: None,
    }
}

pub(super) fn running(entry: &QueueEntry, invocation_id: String) -> QueueEntry {
    QueueEntry {
        state: UnitState::Started,
        worker: Some(Worker::Native { invocation_id }),
        ..entry.clone()
    }
}

/// `before` waits again and carries the refusal; a refusal that stood keeps its time.
pub(super) fn refused(before: QueueEntry, text: String, now: DateTime<Utc>) -> QueueEntry {
    let since = before
        .refused
        .as_ref()
        .map_or(now, |standing| standing.since);
    QueueEntry {
        refused: Some(StartRefusal { since, text }),
        ..before
    }
}
