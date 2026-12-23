use crate::models::stage::units::Lane;
use crate::units::queue::{QueueEntry, UnitKind, UnitQueue, UnitState, Verdict};

/// The id of the unscoped review; `review-final-<n>` when a unit has that name.
pub const UNSCOPED_REVIEW_ID: &str = "review-final";
/// A report's `scope` may name at most this many files (`MAX_SCOPE_FILES` of
/// `verify/review/report.rs`, private there); more are left to the unscoped review.
pub const MAX_REVIEW_SCOPE: usize = 100;

/// DP6: the scoped review entry of a passed writer entry; None when nothing is
/// due, when more than `MAX_REVIEW_SCOPE` files are, and once the unscoped
/// review was queued: from then on re-reviews are the stage session's.
pub fn scoped_review(queue: &UnitQueue, entry: &QueueEntry, due: &[String]) -> Option<QueueEntry> {
    if queue.unscoped_review_queued {
        return None;
    }
    let scope: Vec<_> = due
        .iter()
        .filter(|f| entry.owns.is_empty() || owned(&entry.owns, f))
        .cloned()
        .collect();
    if scope.is_empty() || scope.len() > MAX_REVIEW_SCOPE {
        return None;
    }
    Some(review_entry(next_review_id(queue)?, Some(scope)))
}

fn is_free(queue: &UnitQueue, id: &str) -> bool {
    !queue.units.iter().any(|e| e.id == id)
}

fn next_review_id(queue: &UnitQueue) -> Option<String> {
    (1..)
        .map(|n| format!("review-{n}"))
        .find(|id| is_free(queue, id))
}

fn unscoped_id(queue: &UnitQueue) -> Option<String> {
    if is_free(queue, UNSCOPED_REVIEW_ID) {
        return Some(UNSCOPED_REVIEW_ID.into());
    }
    (2..)
        .map(|n| format!("{UNSCOPED_REVIEW_ID}-{n}"))
        .find(|id| is_free(queue, id))
}

/// DP6: the one unscoped review entry, when it is due.
pub fn unscoped_review(queue: &UnitQueue) -> Option<QueueEntry> {
    if queue.unscoped_review_queued
        || !queue.units.iter().any(QueueEntry::is_writer)
        || super::ready::exhausted_writer(queue)
        || queue.units.iter().any(|e| {
            (e.is_writer() && e.verdict != Some(Verdict::Passed))
                || (e.kind == UnitKind::Review
                    && matches!(
                        e.state,
                        UnitState::Waiting | UnitState::Admitted | UnitState::Started
                    ))
        })
    {
        return None;
    }
    Some(review_entry(unscoped_id(queue)?, None))
}

/// The lane selects the provider; the guard's reviewer pin selects model and effort.
fn review_entry(id: String, scope: Option<Vec<String>>) -> QueueEntry {
    QueueEntry {
        id,
        kind: UnitKind::Review,
        lane: Lane::Opus,
        agent_type: Some(crate::verify::review::gate::REVIEWER_AGENT_TYPE.into()),
        model: None,
        effort: None,
        brief: String::new(),
        plan_brief: String::new(),
        after: vec![],
        owns: vec![],
        check: vec![],
        scope,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: vec![],
    }
}

/// Whether `path` lies at or beneath one of `owns` (component-wise), or matches
/// one as a glob. Both are from the repository root.
pub fn owned(owns: &[String], path: &str) -> bool {
    let path = path
        .strip_prefix("./")
        .unwrap_or(path)
        .trim_end_matches('/');
    owns.iter().any(|o| {
        let o = o.strip_prefix("./").unwrap_or(o).trim_end_matches('/');
        let o = o.strip_suffix("/**").unwrap_or(o);
        !o.is_empty() && (path == o || path.strip_prefix(o).is_some_and(|s| s.starts_with('/')))
    }) || crate::verify::contracts::harness_matches(path, owns)
}

/// DP6: the changed paths no unit of the queue owns, sorted, without duplicates.
pub fn stray_paths(queue: &UnitQueue, changed: &[String]) -> Vec<String> {
    let mut paths: Vec<_> = changed
        .iter()
        .filter(|p| {
            !queue
                .units
                .iter()
                .any(|e| e.is_writer() && owned(&e.owns, p))
        })
        .cloned()
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

#[cfg(test)]
#[path = "reviews_tests.rs"]
mod tests;
