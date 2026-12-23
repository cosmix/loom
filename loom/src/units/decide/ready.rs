use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::models::stage::units::UnitSpec;
use crate::units::queue::{QueueEntry, UnitQueue};

/// Sets each implement or lead entry's `held` to whether `held` names its id.
pub fn apply_held(_queue: &mut UnitQueue, _held: &HashSet<String>) {
    todo!("replaced by stage dispatch")
}

/// DP1: carries each unit's effective `owns` (`fill::rooted`) into its entry, whatever the entry's
/// state. An implement entry and an open-design lead take them as they are; any
/// other writer entry of the unit keeps its paths and gains the missing ones (a
/// conflict lead also owns the other unit's files). Review entries and ids that
/// name no unit are untouched.
pub fn apply_owns(_queue: &mut UnitQueue, _units: &[UnitSpec]) {
    todo!("replaced by stage dispatch")
}

/// Indices of waiting, unheld entries whose every `after` names an entry with verdict Passed.
pub fn ready_waiting(_queue: &UnitQueue) -> Vec<usize> {
    todo!("replaced by stage dispatch")
}

/// AD1's retry hold: the time before which a waiting entry whose newest attempt
/// ended by a throttle is no candidate: `BACKOFF_HOLD_SECS * same_rung_requeues`
/// seconds after that attempt's `ended_at`. None for any other entry.
pub fn retry_not_before(_entry: &QueueEntry) -> Option<DateTime<Utc>> {
    todo!("replaced by stage dispatch")
}

/// Every writer entry passed, the unscoped review queued, and no review entry
/// waiting, admitted or started.
pub fn is_drained(_queue: &UnitQueue) -> bool {
    todo!("replaced by stage dispatch")
}

/// Sets `drained_at` to `now` when the queue drained and it was None; clears it when not drained.
pub fn note_drained(_queue: &mut UnitQueue, _now: DateTime<Utc>) {
    todo!("replaced by stage dispatch")
}

/// A writer entry with verdict Exhausted or Undecided stands.
pub fn exhausted_writer(_queue: &UnitQueue) -> bool {
    todo!("replaced by stage dispatch")
}
