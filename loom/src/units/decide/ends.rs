use super::fill::{set_lane, EXCEPTION_AGENT, LEAD_AGENT};
use crate::models::stage::units::Lane;
use crate::native_worker::model::{CancelRequest, NativeUnitState, Outcome, Ownership, Phase};
use crate::units::bind::ClaudeEnd;
use crate::units::efforts::LaneEfforts;
use crate::units::lane;
use crate::units::queue::{AttemptEnd, AttemptRecord, QueueEntry, UnitKind, UnitState, Verdict};
use chrono::{DateTime, Utc};
const MAX_SAME_RUNG_REQUEUES: u8 = 2;
// These identify the cancellation written by runner.rs::cancel_all.
const DAEMON: &str = "daemon";
const DAEMON_STOPPED: &str = "daemon stopped";
/// DP3: classification of a worker's end.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerEnd {
    Succeeded,
    Requeue(AttemptEnd, String),
    OwnFailure(String),
}
/// DP3: classify a native end only after its processes are released.
pub fn native_end(
    state: &NativeUnitState,
    cancel: Option<&CancelRequest>,
    started_at: Option<DateTime<Utc>>,
) -> Option<WorkerEnd> {
    if state.phase != Phase::Terminal || state.ownership != Ownership::Released {
        return None;
    }
    let reason = state
        .outcome_reason
        .as_deref()
        .unwrap_or("no reason recorded");
    Some(match state.outcome {
        Some(Outcome::Succeeded) => WorkerEnd::Succeeded,
        Some(outcome @ (Outcome::Failed | Outcome::TimedOut)) => {
            if state
                .throttle
                .is_some_and(|(at, retry)| !retry && started_at.is_none_or(|s| at >= s))
            {
                WorkerEnd::Requeue(
                    AttemptEnd::Throttled,
                    format!("ended by a throttle: {reason}"),
                )
            } else {
                WorkerEnd::OwnFailure(format!("{}: {reason}", outcome.label()))
            }
        }
        Some(Outcome::Cancelled) => {
            if cancel.is_some_and(|c| c.by == DAEMON && c.reason == DAEMON_STOPPED) {
                WorkerEnd::Requeue(AttemptEnd::Lost, "cancelled by a daemon stop".into())
            } else {
                WorkerEnd::OwnFailure(format!(
                    "cancelled: {}",
                    cancel.map_or(reason, |c| c.reason.as_str())
                ))
            }
        }
        Some(Outcome::Unknown) | None => {
            WorkerEnd::Requeue(AttemptEnd::Lost, format!("supervisor lost: {reason}"))
        }
    })
}
/// DP3: classify a Claude end.
pub fn claude_end(end: &ClaudeEnd, throttled: bool) -> WorkerEnd {
    match end {
        ClaudeEnd::Returned => WorkerEnd::Succeeded,
        ClaudeEnd::Failed(t) | ClaudeEnd::Cancelled(t) if throttled => {
            WorkerEnd::Requeue(AttemptEnd::Throttled, format!("ended by a throttle: {t}"))
        }
        ClaudeEnd::Failed(t) | ClaudeEnd::Cancelled(t) => WorkerEnd::OwnFailure(t.clone()),
        ClaudeEnd::Lost => WorkerEnd::Requeue(
            AttemptEnd::Lost,
            "lost: the session that started it no longer holds the stage".into(),
        ),
    }
}
/// AD1: lost workers did not return.
pub fn returned(end: &WorkerEnd) -> bool {
    !matches!(end, WorkerEnd::Requeue(AttemptEnd::Lost, _))
}
#[derive(Debug, Clone, PartialEq)]
pub enum Settled {
    ToCheck,
    Passed,
    Requeued,
    OwnFailure(String),
}
fn record(
    entry: &QueueEntry,
    end: AttemptEnd,
    evidence: Option<String>,
    now: DateTime<Utc>,
) -> AttemptRecord {
    AttemptRecord {
        attempt: entry.attempt,
        lane: entry.lane.as_str().into(),
        started_at: entry.started_at,
        ended_at: now,
        end,
        evidence,
    }
}
fn requeue_fields(entry: &mut QueueEntry) {
    entry.attempt += 1;
    entry.state = UnitState::Waiting;
    entry.worker = None;
    entry.started_at = None;
    entry.verdict = None;
    entry.ready_since = None;
    entry.refused = None;
}
/// DP3: settle an end, leaving own failures to escalation.
pub fn settle(
    entry: &mut QueueEntry,
    end: WorkerEnd,
    evidence: Option<String>,
    now: DateTime<Utc>,
) -> Settled {
    if entry.kind == UnitKind::Review {
        return settle_review(entry, end, evidence, now);
    }
    match end {
        WorkerEnd::Succeeded => {
            entry.state = UnitState::Ended;
            if !entry.check.is_empty() {
                entry.verdict = Some(Verdict::Checking);
                Settled::ToCheck
            } else {
                entry.verdict = Some(Verdict::Passed);
                entry
                    .attempts
                    .push(record(entry, AttemptEnd::Passed, evidence, now));
                Settled::Passed
            }
        }
        WorkerEnd::Requeue(kind, why) => {
            if entry.same_rung_requeues < MAX_SAME_RUNG_REQUEUES {
                entry.attempts.push(record(entry, kind, evidence, now));
                entry.same_rung_requeues += 1;
                requeue_fields(entry);
                Settled::Requeued
            } else {
                entry.state = UnitState::Ended;
                Settled::OwnFailure(format!(
                    "{why}; a third such end on one rung counts as an own failure"
                ))
            }
        }
        WorkerEnd::OwnFailure(text) => {
            entry.state = UnitState::Ended;
            Settled::OwnFailure(text)
        }
    }
}
fn settle_review(
    entry: &mut QueueEntry,
    end: WorkerEnd,
    evidence: Option<String>,
    now: DateTime<Utc>,
) -> Settled {
    let kind = match end {
        WorkerEnd::Succeeded => AttemptEnd::Passed,
        WorkerEnd::Requeue(AttemptEnd::Throttled, _) => AttemptEnd::Throttled,
        _ => AttemptEnd::Lost,
    };
    entry.attempts.push(record(entry, kind, evidence, now));
    if kind != AttemptEnd::Passed && entry.same_rung_requeues < MAX_SAME_RUNG_REQUEUES {
        entry.same_rung_requeues += 1;
        requeue_fields(entry);
        return Settled::Requeued;
    }
    entry.state = UnitState::Ended;
    entry.verdict = Some(Verdict::Passed);
    Settled::Passed
}
/// DP5 and DP9: what an own failure leads to.
#[derive(Debug, Clone, PartialEq)]
pub enum Escalation {
    RungUp(Lane),
    Exception,
    Conflict {
        other: String,
        other_owns: Vec<String>,
    },
    Exhausted,
}
/// DP5: reviews never reach this decision and map to exhausted for completeness.
pub fn escalation(entry: &QueueEntry, conflict: Option<(String, Vec<String>)>) -> Escalation {
    if matches!(entry.kind, UnitKind::Lead | UnitKind::Review) {
        return Escalation::Exhausted;
    }
    if let Some((other, other_owns)) = conflict {
        return Escalation::Conflict { other, other_owns };
    }
    lane::rung_up(entry.lane).map_or(Escalation::Exception, Escalation::RungUp)
}
/// DP5 and DP9: record the failure and apply its escalation.
pub fn escalate(
    entry: &mut QueueEntry,
    escalation: Escalation,
    evidence: Option<String>,
    now: DateTime<Utc>,
    efforts: &LaneEfforts,
) {
    entry
        .attempts
        .push(record(entry, AttemptEnd::OwnFailure, evidence, now));
    match escalation {
        Escalation::Exhausted => {
            entry.state = UnitState::Ended;
            entry.verdict = Some(Verdict::Exhausted);
            return;
        }
        Escalation::RungUp(lane) => set_lane(entry, lane, efforts),
        Escalation::Exception => lead(entry, EXCEPTION_AGENT, efforts.exception()),
        Escalation::Conflict { other_owns, .. } => {
            lead(entry, LEAD_AGENT, efforts.lane(Lane::Opus, false));
            for path in other_owns {
                if !entry.owns.contains(&path) {
                    entry.owns.push(path);
                }
            }
        }
    }
    entry.same_rung_requeues = 0;
    requeue_fields(entry);
}
fn lead(entry: &mut QueueEntry, agent: &str, effort: &str) {
    entry.kind = UnitKind::Lead;
    entry.lane = Lane::Opus;
    entry.agent_type = Some(agent.into());
    entry.model = Some("opus".into());
    entry.effort = Some(effort.into());
}
#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;
