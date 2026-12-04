//! The first signal drains components in ordered steps. The second aborts them.

mod steps;

use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type Task = Box<dyn FnOnce() + Send>;
type Report = Arc<dyn Fn(&str) + Send + Sync>;

/// A failed observer must not strand outstanding drains or stop the sequencer.
fn report_line(report: &Report, line: &str) {
    if catch_unwind(AssertUnwindSafe(|| report(line))).is_err() {
        tracing::warn!("the shutdown reporter panicked");
    }
}

/// Steps drain in declaration order, with hooks within each step draining concurrently.
/// If a step exceeds its budget, the sequencer abandons its outstanding drains.
/// `FinishTurns` has no budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShutdownStep {
    Announce,
    RefuseNew,
    WritePendingText,
    FinishTurns,
}

impl ShutdownStep {
    const ORDER: [Self; 4] = [
        Self::Announce,
        Self::RefuseNew,
        Self::WritePendingText,
        Self::FinishTurns,
    ];

    pub fn budget(self) -> Option<Duration> {
        match self {
            Self::Announce | Self::RefuseNew => Some(Duration::from_secs(2)),
            Self::WritePendingText => Some(Duration::from_secs(8)),
            Self::FinishTurns => None,
        }
    }
}

/// A component's part in shutdown. `drain` runs on its own thread and may
/// block until the component has finished its work; `abort` makes a running
/// `drain` return and must return within a bound it states: the session
/// bridge's waits up to 30 s (`LAUNCH_WAIT`) for a launch in flight.
pub struct ShutdownHook {
    pub name: &'static str,
    pub drain: Box<dyn FnOnce() + Send>,
    pub abort: Box<dyn FnOnce() + Send>,
}

/// A registered hook. `drain` is taken when it starts; `abort` is taken
/// when it runs or when the drain returns, so each runs at most once.
struct Slot {
    step: ShutdownStep,
    /// Counted by drain waiters until completion, abandonment or cancellation.
    outstanding: bool,
    name: &'static str,
    drain: Option<Task>,
    abort: Option<Task>,
}

#[derive(Default)]
struct State {
    hooks: Vec<Slot>,
    /// Set by the first `begin` and shared by every drain.
    report: Option<Report>,
    aborted: bool,
    stopping: bool,
    deadlines: [Option<Instant>; 4],
    started_steps: usize,
    sequencing: bool,
}

#[derive(Default)]
struct Inner {
    state: Mutex<State>,
    changed: Condvar,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_idle(&self) {
        let mut state = self.lock();
        while state.sequencing {
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        let Some(report) = state.report.clone() else {
            return;
        };
        while let Some(slot) = state.hooks.iter().find(|slot| slot.outstanding) {
            let step = slot.step;
            drop(state);
            steps::finish_step(self, step, &report);
            state = self.lock();
        }
    }
}

/// The registry of [`ShutdownHook`]s and the stopping flag.
pub struct Shutdown {
    inner: Arc<Inner>,
    budgets: [Option<Duration>; 4],
}

pub(crate) struct DrainWait(Arc<Inner>);

impl DrainWait {
    pub(crate) fn wait(self) {
        self.0.wait_idle();
    }
}

impl Default for Shutdown {
    fn default() -> Self {
        Self::with_budgets(ShutdownStep::ORDER.map(ShutdownStep::budget))
    }
}

impl Shutdown {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn with_budgets(budgets: [Option<Duration>; 4]) -> Self {
        Self {
            inner: Arc::default(),
            budgets,
        }
    }

    /// Drain alongside existing components during the final, unbounded step.
    pub fn register(&self, hook: ShutdownHook) {
        self.register_step(ShutdownStep::FinishTurns, hook);
    }

    pub fn is_stopping(&self) -> bool {
        self.inner.lock().stopping
    }

    pub(crate) fn mark_stopping(&self) {
        self.inner.lock().stopping = true;
    }

    pub(super) fn while_running(&self, action: impl FnOnce()) {
        let state = self.inner.lock();
        if !state.stopping {
            action();
        }
    }

    /// Mark stopping and start the ordered drains. Later calls join the same stop.
    /// The report names waiting, finished and abandoned hooks.
    pub fn begin(&self, report: impl Fn(&str) + Send + Sync + 'static) -> JoinHandle<()> {
        let waiting = self.start_drains(report);
        thread::Builder::new()
            .name("plan-shutdown".into())
            .spawn(move || waiting.wait())
            .unwrap_or_else(|error| self.spawn_failed("shutdown join", error))
    }

    pub(crate) fn start_drains(&self, report: impl Fn(&str) + Send + Sync + 'static) -> DrainWait {
        self.start_sequence(Arc::new(report), spawn_thread)
    }

    fn spawn_failed(&self, thread: &str, error: io::Error) -> ! {
        tracing::error!("could not start the {thread} thread: {error}");
        self.inner.lock().sequencing = false;
        self.inner.changed.notify_all();
        self.abort_all();
        std::process::exit(130);
    }

    #[cfg(test)]
    pub(super) fn begin_with_failed_spawns(&self) {
        self.start_sequence(Arc::new(|_| {}), |_, _| {
            Err(io::Error::other("injected drain spawn failure"))
        });
    }

    /// Second signal: run every abort not yet run whose drain has not
    /// returned (running or never started), in registration order. Drains
    /// not yet started never start.
    pub fn abort_all(&self) {
        let aborts: Vec<Task> = {
            let mut state = self.inner.lock();
            state.stopping = true;
            state.aborted = true;
            state
                .hooks
                .iter_mut()
                .filter_map(|slot| {
                    if slot.drain.take().is_some() {
                        slot.outstanding = false;
                    }
                    slot.abort.take()
                })
                .collect()
        };
        self.inner.changed.notify_all();
        for abort in aborts {
            run_abort(abort);
        }
    }
}

fn run_abort(abort: Task) {
    if catch_unwind(AssertUnwindSafe(abort)).is_err() {
        tracing::warn!("a shutdown abort panicked");
    }
}

type Spawn = fn(&str, Task) -> io::Result<JoinHandle<()>>;

fn spawn_thread(name: &str, task: Task) -> io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name(format!("plan-drain-{name}"))
        .spawn(task)
}

/// The guard also accounts for a panic or a thread that failed to spawn.
fn spawn_drain(
    inner: &Arc<Inner>,
    index: usize,
    name: &'static str,
    drain: Task,
    report: Report,
    spawn: Spawn,
) {
    let done = DrainDone {
        inner: Arc::clone(inner),
        index,
        name,
        report,
    };
    let spawned = spawn(
        name,
        Box::new(move || {
            // The step may have handed this task to the OS just before the second signal.
            if !done.inner.lock().aborted {
                drain();
            }
            drop(done);
        }),
    );
    if let Err(error) = spawned {
        tracing::warn!("could not start the {name} shutdown drain: {error}");
    }
}

struct DrainDone {
    inner: Arc<Inner>,
    index: usize,
    name: &'static str,
    report: Report,
}

impl Drop for DrainDone {
    fn drop(&mut self) {
        self.inner.lock().hooks[self.index].abort = None;
        report_line(&self.report, &format!("finished: {}", self.name));
        self.inner.lock().hooks[self.index].outstanding = false;
        self.inner.changed.notify_all();
    }
}

/// Route SIGINT, SIGTERM and SIGHUP (the `ctrlc` crate's `termination`
/// feature) to `shutdown`. The first signal calls `on_first`, which starts
/// the drain (typically through [`Shutdown::begin`]) and must return
/// promptly: later signals are handled on the same thread. Every later
/// signal runs [`Shutdown::abort_all`] and then `exit(130)`. Fails when a
/// handler is already installed; the crate allows one per process.
pub fn install_signal_handler(
    shutdown: Arc<Shutdown>,
    on_first: Box<dyn Fn() + Send + Sync>,
    exit: fn(i32) -> !,
) -> io::Result<()> {
    let handler = SignalHandler::new(shutdown, on_first, exit);
    ctrlc::set_handler(move || handler.on_signal()).map_err(io::Error::other)
}

pub(super) struct SignalHandler {
    shutdown: Arc<Shutdown>,
    on_first: Box<dyn Fn() + Send + Sync>,
    exit: fn(i32) -> !,
    signals: AtomicUsize,
}

impl SignalHandler {
    pub(super) fn new(
        shutdown: Arc<Shutdown>,
        on_first: Box<dyn Fn() + Send + Sync>,
        exit: fn(i32) -> !,
    ) -> Self {
        Self {
            shutdown,
            on_first,
            exit,
            signals: AtomicUsize::new(0),
        }
    }

    pub(super) fn on_signal(&self) {
        if self.signals.fetch_add(1, Ordering::SeqCst) == 0 {
            (self.on_first)();
        } else {
            self.shutdown.abort_all();
            (self.exit)(130);
        }
    }
}
