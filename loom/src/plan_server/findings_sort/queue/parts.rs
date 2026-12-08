//! What the queue holds: its hooks, a run over a snapshot of ids, and where a run waits or
//! runs.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

use super::{SortSetting, SortSpawner};
use crate::plan_server::findings_sort::SortMode;
use crate::plan_session::bridge::BridgeError;

/// The most entries one sort session is given.
const BATCH: usize = 40;

pub(super) type IdsOf = Box<dyn Fn(&str) -> Vec<String> + Send + Sync>;

pub(super) struct Hooks {
    pub spawner: Arc<dyn SortSpawner>,
    pub setting: Box<dyn Fn() -> SortSetting + Send + Sync>,
    pub unsorted: IdsOf,
    pub recheck: IdsOf,
    pub clock: Box<dyn Fn() -> Instant + Send + Sync>,
}

/// One pass over a snapshot of ids, in batches; no id is sent twice.
pub(super) struct Run {
    pub mode: SortMode,
    snapshot: Vec<String>,
    pub sent: HashSet<String>,
    pub refused: usize,
}

impl Run {
    pub fn new(hooks: &Hooks, feature: &str, mode: SortMode) -> Self {
        let snapshot = match mode {
            SortMode::Unsorted => (hooks.unsorted)(feature),
            SortMode::Recheck => (hooks.recheck)(feature),
        };
        Self {
            mode,
            snapshot,
            sent: HashSet::new(),
            refused: 0,
        }
    }

    pub fn next_batch(&self) -> Vec<String> {
        self.snapshot
            .iter()
            .filter(|id| !self.sent.contains(*id))
            .take(BATCH)
            .cloned()
            .collect()
    }
}

/// A feature waiting for the slot; `run` is set once the run has sent a batch.
pub(super) struct Entry {
    pub feature: String,
    pub mode: SortMode,
    pub run: Option<Run>,
}

pub(super) struct Running {
    pub session: String,
    pub feature: String,
    pub started: Instant,
    pub run: Run,
}

/// Whether a start failed only because the background session slot is taken.
pub(super) fn is_busy(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<BridgeError>(),
        Some(BridgeError::Busy(_))
    )
}

/// Identifies a set of ids, whatever their order.
pub(super) fn hash_of(mut ids: Vec<String>) -> u64 {
    ids.sort_unstable();
    let mut hasher = DefaultHasher::new();
    ids.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn refused_text(count: usize) -> String {
    match count {
        1 => "1 decision was refused".to_owned(),
        n => format!("{n} decisions were refused"),
    }
}
