use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::lock;
use crate::plan_server::live::docs::{WriteOutcome, WriteReason};

pub(super) type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;
pub(super) const PERIOD: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Pending {
    edits: VecDeque<Instant>,
    failed_at: Option<Instant>,
}

pub struct WriteScheduler {
    clock: Clock,
    paths: Mutex<BTreeMap<PathBuf, Pending>>,
}

impl WriteScheduler {
    pub fn new(clock: Clock) -> Self {
        Self {
            clock,
            paths: Mutex::default(),
        }
    }

    pub fn edited(&self, path: &Path) {
        let mut paths = lock(&self.paths);
        let edits = &mut paths.entry(path.into()).or_default().edits;
        let now = (self.clock)();
        if edits.back() != Some(&now) {
            edits.push_back(now);
        }
    }

    pub fn due(&self, now: Instant) -> Vec<(PathBuf, WriteReason)> {
        lock(&self.paths)
            .iter()
            .filter_map(|(path, pending)| {
                if pending
                    .failed_at
                    .is_some_and(|at| now.duration_since(at) < PERIOD)
                {
                    return None;
                }
                let reason = if now.duration_since(*pending.edits.back()?) >= PERIOD {
                    WriteReason::Pause
                } else if now.duration_since(*pending.edits.front()?) >= PERIOD {
                    WriteReason::Interval
                } else {
                    return None;
                };
                Some((path.clone(), reason))
            })
            .collect()
    }

    pub fn written(&self, path: &Path, outcome: &WriteOutcome, taken_at: Instant) {
        let mut paths = lock(&self.paths);
        let Some(pending) = paths.get_mut(path) else {
            return;
        };
        if matches!(outcome, WriteOutcome::Failed { .. }) {
            pending.failed_at = Some((self.clock)());
            // Future takes follow this one. Keep the two scheduling deadlines
            // and all timestamps that still might fall after a take.
            let included = pending.edits.partition_point(|at| *at <= taken_at);
            if included > 2 {
                pending.edits.drain(1..included - 1);
            }
            return;
        }
        pending.failed_at = None;
        while pending.edits.front().is_some_and(|at| *at <= taken_at) {
            pending.edits.pop_front();
        }
        if pending.edits.is_empty() {
            paths.remove(path);
        }
    }

    pub(super) fn pending(&self, path: &Path) -> bool {
        lock(&self.paths).contains_key(path)
    }

    pub fn forget(&self, path: &Path) {
        lock(&self.paths).remove(path);
    }
}
