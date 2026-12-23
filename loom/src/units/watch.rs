//! CU5: what a stage's queue says to its session.
use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};

use crate::utils::text::single_line;

use super::queue::{QueueEntry, UnitQueue, UnitState, Verdict, REFUSED_GRACE_SECS};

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
pub fn answer(queue: &UnitQueue, admitted: Vec<String>, now: DateTime<Utc>) -> Option<QueueAnswer> {
    if !admitted.is_empty() {
        return Some(QueueAnswer::Admitted(admitted));
    }
    if is_drained(queue) {
        return Some(QueueAnswer::Drained);
    }
    if !moving(queue, now).is_empty() {
        return None;
    }
    let lines = decide_lines(queue, now);
    (!lines.is_empty()).then_some(QueueAnswer::Decide(lines))
}

fn is_drained(queue: &UnitQueue) -> bool {
    queue.unscoped_review_queued && queue.units.iter().all(is_finished)
}

/// A passed writer, or a review that ran: nothing is left to decide.
fn is_finished(entry: &QueueEntry) -> bool {
    is_passed(entry) || (!entry.is_writer() && entry.state == UnitState::Ended)
}

fn is_passed(entry: &QueueEntry) -> bool {
    entry.state == UnitState::Ended && entry.verdict == Some(Verdict::Passed)
}

fn moving(queue: &UnitQueue, now: DateTime<Utc>) -> HashSet<&str> {
    let by_id: HashMap<&str, &QueueEntry> = queue
        .units
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect();
    let mut active: HashSet<&str> = queue
        .units
        .iter()
        .filter(|entry| directly_moving(entry, now))
        .map(|entry| entry.id.as_str())
        .collect();

    loop {
        let mut added = false;
        for entry in &queue.units {
            if active.contains(entry.id.as_str()) || !can_start_when_unblocked(entry, now) {
                continue;
            }
            let deps_clear = entry.after.iter().all(|dep| {
                let id = dep.as_str();
                active.contains(id) || by_id.get(id).is_some_and(|e| is_passed(e))
            });
            if deps_clear {
                active.insert(entry.id.as_str());
                added = true;
            }
        }
        if !added {
            return active;
        }
    }
}

fn directly_moving(entry: &QueueEntry, now: DateTime<Utc>) -> bool {
    match entry.state {
        UnitState::Admitted => true,
        UnitState::Ended => matches!(
            entry.verdict,
            Some(Verdict::Checking | Verdict::Unconfirmed)
        ),
        UnitState::Started => refused_past_grace(entry, now).is_none(),
        UnitState::Waiting => false,
    }
}

fn can_start_when_unblocked(entry: &QueueEntry, now: DateTime<Utc>) -> bool {
    entry.state == UnitState::Waiting && !entry.held && refused_past_grace(entry, now).is_none()
}

fn refused_past_grace(entry: &QueueEntry, now: DateTime<Utc>) -> Option<&str> {
    let refusal = entry.refused.as_ref()?;
    (now - refusal.since > Duration::seconds(REFUSED_GRACE_SECS)).then_some(refusal.text.as_str())
}

fn decide_lines(queue: &UnitQueue, now: DateTime<Utc>) -> Vec<String> {
    let mut entries: Vec<&QueueEntry> = queue.units.iter().collect();
    entries.sort_by(|left, right| left.id.cmp(&right.id));
    entries
        .into_iter()
        .filter_map(|entry| decide_line(&queue.stage_id, entry, now))
        .collect()
}

fn decide_line(stage_id: &str, entry: &QueueEntry, now: DateTime<Utc>) -> Option<String> {
    match entry.state {
        UnitState::Ended if entry.verdict == Some(Verdict::Exhausted) => Some(format!(
            "- {}: exhausted after attempt {} on lane {}",
            entry.id,
            entry.attempt,
            entry.lane.as_str(),
        )),
        UnitState::Ended if entry.verdict == Some(Verdict::Undecided) => Some(format!(
            "- {}: undecided: its check could not be judged \
             (its confirmation runs were overlapped by other writers, or its check jobs \
             ended without running the command); see units/{stage_id}/checks/{}-{}.json",
            entry.id, entry.id, entry.attempt,
        )),
        _ if entry.held && !is_finished(entry) => {
            Some(format!("- {}: held by the stage-start check", entry.id))
        }
        UnitState::Waiting => refused_past_grace(entry, now)
            .map(|text| format!("- {}: cannot start: {}", entry.id, single_line(text))),
        UnitState::Started => refused_past_grace(entry, now)
            .map(|text| format!("- {}: cannot go on: {}", entry.id, single_line(text))),
        _ => None,
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
