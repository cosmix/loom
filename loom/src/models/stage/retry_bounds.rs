use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::Stage;

pub const MAX_FAILED_RUNS: u32 = 8;

/// How many applied submission orders are remembered for replay detection.
/// Past this, the smallest is dropped and any order below the new smallest
/// counts as already applied.
pub const MAX_APPLIED_ORDERS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    Completion,
    Check,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetryBounds {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub failed_runs: u32,
    /// The failure that last set the count, including a check that changed and
    /// incurred no charge. Only a job not older than the newest applied job
    /// sets it, so a late older job never overwrites a newer job's failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_runs_fingerprint: Option<String>,
    /// The job that last set the fingerprint or cleared the count. Replaying it
    /// changes nothing, which keeps a retry after a restart idempotent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_runs_job: Option<String>,
    /// Sorted host job submission orders of recently applied jobs, capped at
    /// `MAX_APPLIED_ORDERS`. Order 0 is never recorded. A release keeps them, so
    /// a job applied before the release is still a replay after it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applied_orders: Vec<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_release_at: Option<DateTime<Utc>>,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

impl RetryBounds {
    /// Whether job `job_id`, the stage's `order`th submission, was already
    /// applied. The id alone names a replay. An order is a replay when it was
    /// recorded, or when the list is full and the order is below its smallest
    /// entry (that entry was dropped, so the job is treated as applied). Order 0
    /// names no position: only the id is compared.
    pub fn is_replay(&self, job_id: &str, order: u64) -> bool {
        if self.failed_runs_job.as_deref() == Some(job_id) {
            return true;
        }
        if order == 0 {
            return false;
        }
        if self.applied_orders.binary_search(&order).is_ok() {
            return true;
        }
        self.applied_orders.len() >= MAX_APPLIED_ORDERS
            && self
                .applied_orders
                .first()
                .is_some_and(|&oldest| order < oldest)
    }

    /// Whether `order` trails the newest applied order. Such a job still counts
    /// when it is first applied, but it must not overwrite the newer job's
    /// fingerprint or clear the newer job's failures. Order 0 is never older.
    fn is_older(&self, order: u64) -> bool {
        order != 0
            && self
                .applied_orders
                .last()
                .is_some_and(|&newest| newest > order)
    }

    /// Preview the charge using a duration-normalized fingerprint. Replaying a
    /// job returns the current nonzero count even if that job incurred no charge.
    pub fn failed_runs_after(
        &self,
        job_id: &str,
        order: u64,
        kind: RunKind,
        fingerprint: &str,
    ) -> Option<u32> {
        if self.is_replay(job_id, order) {
            return (self.failed_runs > 0).then_some(self.failed_runs);
        }
        if kind == RunKind::Check && self.failed_runs_fingerprint.as_deref() != Some(fingerprint) {
            return None;
        }
        Some(self.failed_runs.saturating_add(1))
    }

    /// Charges a failed run once. A replayed job changes nothing. An older job
    /// is charged but leaves the fingerprint and job to the newer job.
    pub fn record_failed_run(
        &mut self,
        job_id: &str,
        order: u64,
        kind: RunKind,
        fingerprint: &str,
    ) -> Option<u32> {
        let after = self.failed_runs_after(job_id, order, kind, fingerprint);
        if self.is_replay(job_id, order) {
            return after;
        }
        if let Some(count) = after {
            self.failed_runs = count;
        }
        if !self.is_older(order) {
            self.failed_runs_fingerprint = Some(fingerprint.to_owned());
            self.failed_runs_job = Some(job_id.to_owned());
        }
        self.record_order(order);
        after
    }

    /// Clears the failure count after a passing run. A replayed job changes
    /// nothing. An older job clears nothing, so an old pass never wipes a newer
    /// failure.
    pub fn clear_failed_runs(&mut self, job_id: &str, order: u64) {
        if self.is_replay(job_id, order) {
            return;
        }
        if !self.is_older(order) {
            self.failed_runs = 0;
            self.failed_runs_fingerprint = None;
            self.failed_runs_job = Some(job_id.to_owned());
        }
        self.record_order(order);
    }

    /// Records an applied order, keeping the list sorted and capped by dropping
    /// the smallest. Order 0 names no position and is never recorded.
    fn record_order(&mut self, order: u64) {
        if order == 0 {
            return;
        }
        if let Err(position) = self.applied_orders.binary_search(&order) {
            self.applied_orders.insert(position, order);
        }
        if self.applied_orders.len() > MAX_APPLIED_ORDERS {
            self.applied_orders.remove(0);
        }
    }

    pub fn failed_runs_exhausted(&self) -> bool {
        self.failed_runs >= MAX_FAILED_RUNS
    }
}

impl Stage {
    pub fn release_retry_bounds(&mut self, now: DateTime<Utc>) {
        self.retry = RetryBounds {
            applied_orders: self.retry.applied_orders.clone(),
            review_release_at: Some(now),
            ..RetryBounds::default()
        };
    }
}

#[cfg(test)]
#[path = "retry_bounds_tests.rs"]
mod tests;
