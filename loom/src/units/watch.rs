//! CU5: what a stage's queue says to its session.
use chrono::{DateTime, Utc};

use super::queue::UnitQueue;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueAnswer {
    /// The admitted, unclaimed Claude units, one spawn line each.
    Admitted(Vec<String>),
    Drained,
    /// One line per entry that is exhausted, undecided, held, cannot start, or
    /// cannot go on because its ended worker's processes are not proven stopped.
    Decide(Vec<String>),
}

/// Pure: what the queue says now, or None while it still moves without the session.
pub fn answer(
    _queue: &UnitQueue,
    _admitted: Vec<String>,
    _now: DateTime<Utc>,
) -> Option<QueueAnswer> {
    todo!("replaced by stage claude-units")
}
