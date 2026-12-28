//! The guard's deadline. Claude Code gives a PreToolUse hook 60 seconds
//! (loom's hook settings set no `timeout`) and lets the call run when the
//! hook outlives them, so a guard stuck on adversarial input would allow
//! it. A watchdog thread answers first: past the deadline it refuses the
//! call and exits the process.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// A third of Claude Code's 60 second default hook timeout, and many times
/// the longest real guard run: the slowest guards spawn `git` or `ps` a few
/// times, each bounded at one or two seconds.
pub(super) const GUARD_DEADLINE: Duration = Duration::from_secs(20);

/// The one deadline of a whole `--agy` invocation, payload read included. agy
/// lets the call run when a hook outlives its registered timeout
/// (`fs/permissions/agy_hooks.rs`, `GUARD_TIMEOUT`), so this stays well below
/// it; a test ties the two together.
pub(crate) const AGY_DEADLINE: Duration = Duration::from_secs(7);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Running,
    Answered,
    Expired,
}

type Shared = Arc<(Mutex<State>, Condvar)>;

/// Runs an expiry action unless the guard answers within the deadline.
pub(super) struct Watchdog {
    state: Shared,
    thread: Option<JoinHandle<()>>,
}

impl Watchdog {
    /// Run `on_expiry` on a watchdog thread once `after` passes without
    /// `Watchdog::answer`. It runs holding the state lock, so an answer that
    /// comes while it runs waits for it: the process exits in between, and
    /// the guard's own answer is never written. Should the thread fail to
    /// start, the guard runs without a deadline, as it would without this.
    pub(super) fn arm(after: Duration, on_expiry: impl FnOnce() + Send + 'static) -> Watchdog {
        let state: Shared = Arc::new((Mutex::new(State::Running), Condvar::new()));
        let shared = Arc::clone(&state);
        let thread = thread::Builder::new()
            .name("guard-deadline".into())
            .spawn(move || {
                let (lock, wake) = &*shared;
                let running = lock.lock().unwrap_or_else(PoisonError::into_inner);
                let (mut state, _) = wake
                    .wait_timeout_while(running, after, |state| *state == State::Running)
                    .unwrap_or_else(PoisonError::into_inner);
                if *state == State::Running {
                    *state = State::Expired;
                    on_expiry();
                }
            })
            .ok();
        Watchdog { state, thread }
    }

    /// Claim the answer for the guard; false when the deadline passed first.
    pub(super) fn answer(mut self) -> bool {
        let answered = self.claim();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        answered
    }

    fn claim(&self) -> bool {
        let (lock, wake) = &*self.state;
        let mut state: MutexGuard<State> = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let answered = *state == State::Running;
        if answered {
            *state = State::Answered;
        }
        wake.notify_all();
        answered
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.claim();
    }
}
