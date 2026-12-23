use chrono::{DateTime, Utc};

use crate::models::stage::units::Lane;
use crate::native_worker::model::{CancelRequest, NativeUnitState};
use crate::units::bind::ClaudeEnd;
use crate::units::queue::{AttemptEnd, QueueEntry};

/// How a worker ended, as DP3 sorts it.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerEnd {
    Succeeded,
    /// Throttle (`AttemptEnd::Throttled`) or lost, supervisor lost or daemon stop
    /// (`AttemptEnd::Lost`), with a line saying which.
    Requeue(AttemptEnd, String),
    OwnFailure(String),
}

/// None while the invocation has not ended or its processes are not released
/// (`Ownership::Held` and `Ownership::Unverified` alike).
pub fn native_end(
    _state: &NativeUnitState,
    _cancel: Option<&CancelRequest>,
    _started_at: Option<DateTime<Utc>>,
) -> Option<WorkerEnd> {
    todo!("replaced by stage dispatch")
}

/// `throttled`: a lagging signal of this worker at or after its start.
pub fn claude_end(_end: &ClaudeEnd, _throttled: bool) -> WorkerEnd {
    todo!("replaced by stage dispatch")
}

/// The worker's end counts for AD1's growth (returned; not lost, not a daemon stop).
pub fn returned(_end: &WorkerEnd) -> bool {
    todo!("replaced by stage dispatch")
}

/// What the tick does after `settle`.
#[derive(Debug, Clone, PartialEq)]
pub enum Settled {
    /// Verdict Checking: run the check (DP4).
    ToCheck,
    /// Verdict Passed.
    Passed,
    /// Waiting again on the same rung, attempt raised: write its attempt brief.
    Requeued,
    /// An own failure: call `escalate`.
    OwnFailure(String),
}

/// DP3 for one ended worker. Appends no attempt record for `ToCheck` (the
/// check's verdict appends it) and for `OwnFailure` (`escalate` appends it).
/// A review entry whose worker ended without success is `Requeued` like a lost
/// one; at its third such end it is `Passed`, never `OwnFailure`.
pub fn settle(
    _entry: &mut QueueEntry,
    _end: WorkerEnd,
    _evidence: Option<String>,
    _now: DateTime<Utc>,
) -> Settled {
    todo!("replaced by stage dispatch")
}

/// What an own failure leads to (DP5, DP9).
#[derive(Debug, Clone, PartialEq)]
pub enum Escalation {
    RungUp(Lane),
    /// Top rung: `EXCEPTION_AGENT` at `EXCEPTION_EFFORT`.
    Exception,
    /// The failing output names a path `other` owns: `LEAD_AGENT`.
    Conflict {
        other: String,
        other_owns: Vec<String>,
    },
    /// A lead entry failed: verdict Exhausted.
    Exhausted,
}

/// The escalation for an entry that failed; `conflict` is the other unit and its owns.
pub fn escalation(_entry: &QueueEntry, _conflict: Option<(String, Vec<String>)>) -> Escalation {
    todo!("replaced by stage dispatch")
}

/// Applies it: appends the failed attempt's record, then either queues the
/// next attempt (waiting, attempt raised, requeue count 0) or ends the entry Exhausted.
pub fn escalate(
    _entry: &mut QueueEntry,
    _escalation: Escalation,
    _evidence: Option<String>,
    _now: DateTime<Utc>,
) {
    todo!("replaced by stage dispatch")
}
