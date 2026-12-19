//! Context-owned module workers, including asynchronous HTTP jobs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{bail, Result};

struct Worker {
    name: &'static str,
    handle: JoinHandle<()>,
    stop: Option<Arc<AtomicBool>>,
}

/// Longest a worker owned with a stop flag may wait before it reads the flag again.
/// [`Background::stop_and_join`] runs inside the server's three-second stop
/// budget, and it joins workers one after another, so a worker that sleeps
/// until its next periodic tick spends that budget doing nothing.
pub(crate) const STOP_POLL: Duration = Duration::from_millis(100);

#[derive(Default)]
struct State {
    workers: Vec<Worker>,
    /// Consumers of what the other workers emit; stopped once every other worker has ended.
    last: Vec<Worker>,
    failed: Vec<&'static str>,
}

#[derive(Default)]
pub(super) struct Background(Mutex<State>);

impl super::context::PlanContext {
    /// Own a worker that consumes what other workers emit while they stop: its `stop` is set
    /// only after every worker owned through `own_worker` has been joined.
    pub(crate) fn own_last_worker(
        &self,
        name: &'static str,
        handle: JoinHandle<()>,
        stop: Arc<AtomicBool>,
    ) {
        self.background.own_last(name, handle, stop);
    }
}

impl Background {
    pub(super) fn own(
        &self,
        name: &'static str,
        handle: JoinHandle<()>,
        stop: Option<Arc<AtomicBool>>,
    ) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.reap_finished();
        state.workers.push(Worker { name, handle, stop });
    }

    /// Own a worker that is stopped only after every worker owned by `own` has been joined.
    pub(super) fn own_last(
        &self,
        name: &'static str,
        handle: JoinHandle<()>,
        stop: Arc<AtomicBool>,
    ) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.reap_finished();
        let stop = Some(stop);
        state.last.push(Worker { name, handle, stop });
    }

    /// Called after request and shutdown-hook admission has ended. A running
    /// worker can register a descendant; repeat until all such parents finish.
    pub(super) fn stop_and_join(&self) -> Result<()> {
        loop {
            let workers = {
                let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                if state.workers.is_empty() {
                    std::mem::take(&mut state.last)
                } else {
                    std::mem::take(&mut state.workers)
                }
            };
            if workers.is_empty() {
                let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                if !state.failed.is_empty() {
                    bail!("planning workers panicked: {}", state.failed.join(", "));
                }
                return Ok(());
            }
            self.stop_join(workers);
        }
    }

    fn stop_join(&self, workers: Vec<Worker>) {
        for worker in &workers {
            if let Some(stop) = &worker.stop {
                stop.store(true, Ordering::SeqCst);
            }
        }
        for worker in workers {
            if worker.handle.join().is_err() {
                self.0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .failed
                    .push(worker.name);
            }
        }
    }
}

impl State {
    fn reap_finished(&mut self) {
        for list in [&mut self.workers, &mut self.last] {
            let mut index = 0;
            while index < list.len() {
                if list[index].handle.is_finished() {
                    let worker = list.swap_remove(index);
                    if worker.handle.join().is_err() {
                        self.failed.push(worker.name);
                    }
                } else {
                    index += 1;
                }
            }
        }
    }
}
