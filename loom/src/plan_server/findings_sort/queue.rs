//! The project-wide queue of findings sorts: at most one sort session at a time, features
//! waiting in the order they asked. The queue lives in memory and reaches sessions only through
//! [`SortSpawner`], whose calls (all but `changed`) are made under the queue's lock, so an
//! implementation must never call back into the queue from them.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::SortMode;
use crate::plan_server::wire::trace::{FindingsSortStateView, FindingsSortView};

mod parts;
mod run;

use parts::{Hooks, IdsOf};
use run::State;

/// What the queue needs from the sessions that sort.
pub trait SortSpawner: Send + Sync {
    /// Starts one sort session for `feature` over `ids`; returns its session id.
    fn start_sort(&self, feature: &str, ids: &[String], mode: SortMode) -> anyhow::Result<String>;
    /// Ends a running sort session (timeout or shutdown).
    fn stop(&self, session: &str);
    /// Applies the ended session's result; called once per started session.
    fn finish(&self, session: &str) -> SortFinish;
    /// The feature's sort state changed.
    fn changed(&self, feature: &str);
}

/// What an ended sort session left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortFinish {
    NoResult,
    /// The result file could not be read or is no sort result.
    Malformed(String),
    /// The result was read, but the ledger could not take it (its lock, its write).
    Unapplied(String),
    Applied {
        applied: usize,
        refused: usize,
    },
}

/// The `plan.findings_sort` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortSetting {
    Auto,
    Manual,
    Off,
    /// The setting could not be read: nothing sorts, as with `Off`.
    Unreadable,
}

impl SortSetting {
    /// Whether no sort may start.
    fn is_off(self) -> bool {
        matches!(self, Self::Off | Self::Unreadable)
    }
}

/// Why a sort is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    TraceLoad,
    SortNow,
    PlanDone,
}

/// The answer to a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requested {
    Started,
    Queued,
    Ignored,
    Refused(String),
}

/// Where a feature's sort stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortState {
    pub state: SortPhase,
    pub detail: Option<String>,
    pub unsorted: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortPhase {
    Idle,
    Queued,
    Running,
    Failed,
    Off,
    Manual,
}

pub struct SortQueue {
    hooks: Hooks,
    state: Mutex<State>,
}

impl SortQueue {
    /// `unsorted` names a feature's open, unpinned entries the sort has not read; `recheck`
    /// every open, unpinned entry. Both and `setting` are read afresh each time.
    pub fn new(
        spawner: Arc<dyn SortSpawner>,
        setting: Box<dyn Fn() -> SortSetting + Send + Sync>,
        unsorted: IdsOf,
        recheck: IdsOf,
        clock: Box<dyn Fn() -> Instant + Send + Sync>,
    ) -> Self {
        Self {
            hooks: Hooks {
                spawner,
                setting,
                unsorted,
                recheck,
                clock,
            },
            state: Mutex::new(State::new()),
        }
    }

    pub fn request(&self, feature: &str, trigger: Trigger) -> Requested {
        self.transition(|state, hooks| state.request(hooks, feature, trigger))
    }

    /// A bridge session ended; one the queue did not start is ignored.
    pub fn session_ended(&self, session: &str) {
        self.transition(|state, hooks| state.session_ended(hooks, session, None));
    }

    /// A bridge session failed; `detail` is what the page shows when it left no result.
    pub fn session_failed(&self, session: &str, detail: &str) {
        self.transition(|state, hooks| state.session_ended(hooks, session, Some(detail)));
    }

    /// The background session slot is free: a waiting sort may start.
    pub fn background_slot_freed(&self) {
        self.transition(|state, hooks| state.drain(hooks));
    }

    /// Ends a sort that has run past its time limit and starts a waiting one.
    pub fn tick(&self) {
        self.transition(|state, hooks| state.tick(hooks));
    }

    /// Stops accepting requests, ends a running sort and forgets the waiting ones.
    pub fn shutdown(&self) {
        self.transition(|state, hooks| state.shutdown(hooks));
    }

    pub fn state(&self, feature: &str) -> SortState {
        let tracked = self.lock().tracked(feature);
        let (state, detail) = tracked.unwrap_or_else(|| match (self.hooks.setting)() {
            SortSetting::Auto => (SortPhase::Idle, None),
            SortSetting::Manual => (SortPhase::Manual, None),
            SortSetting::Off => (SortPhase::Off, None),
            SortSetting::Unreadable => (SortPhase::Off, Some(run::UNREADABLE_SETTING.to_owned())),
        });
        SortState {
            state,
            detail,
            unsorted: (self.hooks.unsorted)(feature).len(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs one transition under the lock, then announces every feature it changed.
    fn transition<T>(&self, step: impl FnOnce(&mut State, &Hooks) -> T) -> T {
        let (answer, changed) = {
            let mut state = self.lock();
            let before = state.views();
            let answer = step(&mut state, &self.hooks);
            (answer, state.changed_since(&before))
        };
        for feature in changed {
            self.hooks.spawner.changed(&feature);
        }
        answer
    }
}

impl From<SortState> for FindingsSortView {
    fn from(sort: SortState) -> Self {
        let state = match sort.state {
            SortPhase::Idle => FindingsSortStateView::Idle,
            SortPhase::Queued => FindingsSortStateView::Queued,
            SortPhase::Running => FindingsSortStateView::Running,
            SortPhase::Failed => FindingsSortStateView::Failed,
            SortPhase::Off => FindingsSortStateView::Off,
            SortPhase::Manual => FindingsSortStateView::Manual,
        };
        Self {
            state,
            detail: sort.detail,
            unsorted: sort.unsorted,
        }
    }
}
