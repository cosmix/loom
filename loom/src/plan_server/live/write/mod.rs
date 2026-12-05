mod attempt;
mod flight;
mod scheduler;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod fault;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub use fault::WriteFault;
pub use scheduler::WriteScheduler;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use super::disk::DiskMerger;
use super::docs::{DocWriter, LiveDocs, LiveEvent, WriteOutcome, WriteReason};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::oplog::{self, OpEvent};
use crate::plan_server::live::Live;
use crate::plan_server::shutdown::ShutdownHook;
use crate::plan_server::wire::live_writing::{WriteStatus, WritingMessage};
use anyhow::Result;
use flight::Flights;
use scheduler::{Clock, PERIOD};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn timed_out() -> WriteOutcome {
    WriteOutcome::Failed {
        reason: "timed out".into(),
    }
}

type Merge = dyn Fn(&Path) -> Result<()> + Send + Sync;

/// D1: a document whose encoded history passes this size is written, dropped
/// and rebuilt from its file once no update arrived for `REBUILD_IDLE`.
const REBUILD_STATE_BYTES: usize = 16 << 20;
const REBUILD_IDLE: Duration = Duration::from_secs(60);
/// Encoding every idle document's history costs a full pass; sweep sparingly.
const REBUILD_SWEEP: Duration = Duration::from_secs(10);

struct Rebuild {
    limits: Mutex<(usize, Duration)>,
    last_sweep: Mutex<Option<Instant>>,
}

pub struct Writer {
    work: Arc<Work>,
    inline: bool,
}

struct Work {
    docs: Weak<LiveDocs>,
    merge: Box<Merge>,
    clock: Clock,
    scheduler: WriteScheduler,
    flights: Arc<Flights>,
    statuses: Mutex<HashMap<PathBuf, WriteStatus>>,
    rebuild: Rebuild,
}

impl Writer {
    pub fn new(docs: Arc<LiveDocs>, merger: Arc<DiskMerger>) -> Arc<Self> {
        Self::build(
            &docs,
            Arc::new(Instant::now),
            Box::new(move |p| merger.merge_now(p)),
            false,
        )
    }

    #[cfg(test)]
    pub fn for_tests(docs: Arc<LiveDocs>, clock: Clock) -> Arc<Self> {
        let weak = Arc::downgrade(&docs);
        let merge = move |path: &Path| {
            let docs = weak
                .upgrade()
                .ok_or_else(|| anyhow::anyhow!("documents closed"))?;
            DiskMerger::for_tests(docs, Arc::default()).merge_now(path)
        };
        Self::build(&docs, clock, Box::new(merge), true)
    }

    fn build(docs: &Arc<LiveDocs>, clock: Clock, merge: Box<Merge>, inline: bool) -> Arc<Self> {
        let work = Work {
            docs: Arc::downgrade(docs),
            merge,
            scheduler: WriteScheduler::new(clock.clone()),
            clock,
            flights: Arc::default(),
            statuses: Mutex::default(),
            rebuild: Rebuild {
                limits: Mutex::new((REBUILD_STATE_BYTES, REBUILD_IDLE)),
                last_sweep: Mutex::default(),
            },
        };
        Arc::new(Self {
            work: Arc::new(work),
            inline,
        })
    }

    pub fn tick(&self) {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        if catch_unwind(AssertUnwindSafe(|| {
            for (path, reason) in self.work.scheduler.due((self.work.clock)()) {
                if catch_unwind(AssertUnwindSafe(|| self.run_inline(&path, reason))).is_err() {
                    tracing::error!(path = %path.display(), "scheduled live write panicked");
                }
            }
        }))
        .is_err()
        {
            tracing::error!("live writer tick panicked");
        }
        if catch_unwind(AssertUnwindSafe(|| self.rebuild_large())).is_err() {
            tracing::error!("live document rebuild sweep panicked");
        }
    }

    #[cfg(test)]
    pub fn set_rebuild_limits(&self, max_state: usize, idle: Duration) {
        *lock(&self.work.rebuild.limits) = (max_state, idle);
    }

    // Holds no lock while a document is written and rebuilt.
    fn rebuild_large(&self) {
        let now = (self.work.clock)();
        {
            let mut last = lock(&self.work.rebuild.last_sweep);
            if last.is_some_and(|at| now.saturating_duration_since(at) < REBUILD_SWEEP) {
                return;
            }
            *last = Some(now);
        }
        let Some(docs) = self.work.docs.upgrade() else {
            return;
        };
        let (max_state, idle) = *lock(&self.work.rebuild.limits);
        docs.rebuild_all_large(max_state, idle);
    }

    fn run_inline(&self, path: &Path, reason: WriteReason) -> WriteOutcome {
        let Some(_flight) = self.work.flights.acquire(path, Instant::now() + PERIOD) else {
            return timed_out();
        };
        self.work.write(path, reason)
    }
}

impl DocWriter for Writer {
    fn edited(&self, path: &Path) {
        if let Some(docs) = self.work.docs.upgrade() {
            let mut statuses = lock(&self.work.statuses);
            if docs.write_state(path) == Some(true) {
                self.work.scheduler.edited(path);
                Work::status(&docs, &mut statuses, path, WriteStatus::Saving, None);
            }
        }
    }

    fn write_now(&self, path: &Path, reason: WriteReason) -> WriteOutcome {
        if self.inline {
            return self.run_inline(path, reason);
        }
        let deadline = Instant::now() + PERIOD;
        let Some(flight) = self.work.flights.acquire(path, deadline) else {
            return timed_out();
        };
        let work = self.work.clone();
        let target = path.to_owned();
        let (send, recv) = mpsc::sync_channel(1);
        // A blocking filesystem call cannot be moved off the caller after it hangs.
        let spawned = thread::Builder::new()
            .name("loom-plan-live-write-now".into())
            .spawn(move || {
                let _flight = flight;
                let _ = send.send(work.write(&target, reason));
            });
        if let Err(error) = spawned {
            let outcome = self
                .work
                .failed(path, &error.to_string(), attempt::WRITE_FAILED.into());
            if let Some(docs) = self.work.docs.upgrade() {
                self.work
                    .complete(&docs, path, &outcome, (self.work.clock)());
            }
            return outcome;
        }
        recv.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|_| timed_out())
    }

    fn last_close(&self, path: &Path) -> bool {
        matches!(
            self.write_now(path, WriteReason::LastClose),
            WriteOutcome::Written { .. } | WriteOutcome::Unchanged
        )
    }

    fn forget(&self, path: &Path) {
        let mut statuses = lock(&self.work.statuses);
        self.work.scheduler.forget(path);
        statuses.remove(path);
    }
}

pub(super) fn spawn_writer(
    ctx: &Arc<PlanContext>,
    live: &Arc<Live>,
    merger: Arc<DiskMerger>,
) -> Option<(Arc<Writer>, mpsc::Sender<()>)> {
    if !ctx.is_hosted() {
        return None;
    }
    let docs = live.docs.clone();
    let writer = Writer::new(docs.clone(), merger);
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let driver = writer.clone();
    let (start, ready) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("loom-plan-live-write".into())
        .spawn(move || {
            if ready.recv().is_err() {
                return;
            }
            while !stopping.load(Ordering::Acquire) {
                driver.tick();
                thread::sleep(Duration::from_millis(200));
            }
            for path in docs.dirty_paths() {
                driver.run_inline(&path, WriteReason::Shutdown);
            }
            docs.clear_writer();
        });
    match spawned {
        Ok(handle) => {
            ctx.own_worker("loom-plan-live-write", handle, Some(stop));
            Some((writer, start))
        }
        Err(error) => {
            tracing::error!(%error, "could not start live writer");
            None
        }
    }
}

pub fn shutdown_hook(docs: &Arc<LiveDocs>) -> ShutdownHook {
    let docs = docs.clone();
    let abort = Arc::new(AtomicBool::new(false));
    let cancelled = abort.clone();
    ShutdownHook {
        name: "live-write",
        drain: Box::new(move || {
            for path in docs.dirty_paths() {
                if cancelled.load(Ordering::Acquire) {
                    break;
                }
                let _ = docs.write_now(&path, WriteReason::Shutdown);
            }
        }),
        abort: Box::new(move || abort.store(true, Ordering::Release)),
    }
}
