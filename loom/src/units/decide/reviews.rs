use crate::units::queue::{QueueEntry, UnitQueue};

/// The id of the unscoped review; `review-final-<n>` when a unit has that name.
pub const UNSCOPED_REVIEW_ID: &str = "review-final";
/// A report's `scope` may name at most this many files (`MAX_SCOPE_FILES` of
/// `verify/review/report.rs`, private there); more are left to the unscoped review.
pub const MAX_REVIEW_SCOPE: usize = 100;

/// DP6: the scoped review entry of a passed writer entry; None when nothing is
/// due, when more than `MAX_REVIEW_SCOPE` files are, and once the unscoped
/// review was queued: from then on re-reviews are the stage session's.
pub fn scoped_review(
    _queue: &UnitQueue,
    _entry: &QueueEntry,
    _due: &[String],
) -> Option<QueueEntry> {
    todo!("replaced by stage dispatch")
}

/// DP6: the one unscoped review entry, when it is due.
pub fn unscoped_review(_queue: &UnitQueue) -> Option<QueueEntry> {
    todo!("replaced by stage dispatch")
}

/// Whether `path` lies at or beneath one of `owns` (component-wise), or matches
/// one as a glob. Both are from the repository root.
pub fn owned(_owns: &[String], _path: &str) -> bool {
    todo!("replaced by stage dispatch")
}

/// DP6: the changed paths no unit of the queue owns, sorted, without duplicates.
pub fn stray_paths(_queue: &UnitQueue, _changed: &[String]) -> Vec<String> {
    todo!("replaced by stage dispatch")
}
