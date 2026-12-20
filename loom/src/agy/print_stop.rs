//! The stop handle of one confined agy run.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Where a handle's one run stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Running,
    Done,
}

#[derive(Debug, Default)]
struct StopState {
    flag: Arc<AtomicBool>,
    phase: Mutex<Phase>,
    changed: Condvar,
}

/// Ends one run from any thread, including a signal handler. Clones share one
/// state. A stop sets a flag the run's owner thread polls; the owner alone
/// signals and reaps the confined process.
///
/// A handle serves one run: after `spawn_print` or `usage_json` used it, a second
/// use is refused. A stop after the run ended does nothing.
#[derive(Debug, Clone, Default)]
pub struct PrintStop(Arc<StopState>);

impl PrintStop {
    pub fn new() -> Self {
        Self::default()
    }

    /// A handle that shares `flag`: a stop sets it, and setting it (from a
    /// shutdown handler, say) stops the run. The run itself never stores to
    /// the flag, so a deadline or a normal exit leaves it as it was.
    pub fn from_flag(flag: Arc<AtomicBool>) -> Self {
        Self(Arc::new(StopState {
            flag,
            ..StopState::default()
        }))
    }

    /// Idempotent, and an atomic store only: safe inside a signal handler's
    /// closure.
    pub fn stop(&self) {
        self.0.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.flag.load(Ordering::SeqCst)
    }

    /// Stops the run, then blocks until its owner thread finished teardown or
    /// `limit` passed. True when teardown finished, and at once when no run
    /// was started with this handle or the run already ended.
    pub fn stop_and_wait(&self, limit: Duration) -> bool {
        self.stop();
        let phase = self.lock();
        let (phase, _) = self
            .0
            .changed
            .wait_timeout_while(phase, limit, |phase| *phase == Phase::Running)
            .unwrap_or_else(PoisonError::into_inner);
        *phase != Phase::Running
    }

    /// Moves `Idle` to `Running`, or refuses a handle that already served a
    /// run. The guard moves to `Done` when dropped, on a panic as well.
    pub(super) fn begin(&self) -> anyhow::Result<RunGuard> {
        let mut phase = self.lock();
        if *phase != Phase::Idle {
            anyhow::bail!("this stop handle already served a run");
        }
        *phase = Phase::Running;
        Ok(RunGuard(self.clone()))
    }

    #[cfg(test)]
    pub(super) fn phase(&self) -> Phase {
        *self.lock()
    }

    fn lock(&self) -> MutexGuard<'_, Phase> {
        self.0.phase.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Marks the run `Done` and wakes every waiter when the owner is finished.
pub(super) struct RunGuard(PrintStop);

impl Drop for RunGuard {
    fn drop(&mut self) {
        *self.0.lock() = Phase::Done;
        self.0 .0.changed.notify_all();
    }
}
