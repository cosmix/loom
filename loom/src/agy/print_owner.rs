//! The owner thread of one confined agy run: the only code that watches the
//! deadline and the stop handle, and that retires the confined process.
//!
//! Everything here is generic over [`Confined`], so the rules are tested
//! without a process; `print_run.rs` supplies the real boundary.

use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};

use super::stop::{PrintStop, RunGuard};
use super::AgyRunEnd;
use crate::native_worker::boundary::Quiescence;
use crate::native_worker::ids::REAP_GRACE_SECS;

/// How often the owner looks at the stop handle and the deadline.
const POLL: Duration = Duration::from_millis(50);

/// The stderr kept for an error message.
const STDERR_TAIL_BYTES: usize = 8 * 1024;

/// The pipes of a confined process.
pub(super) struct ConfinedIo {
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Box<dyn Read + Send>,
    pub stderr: Box<dyn Read + Send>,
}

/// A started confined process, as the owner sees it.
pub(super) trait Confined: Send {
    /// The pipes, once.
    fn take_io(&mut self) -> ConfinedIo;
    /// The leader has exited, observed without reaping it.
    fn exited(&mut self) -> bool;
    /// Ends and proves the process gone and releases its run directory when
    /// that is proven. `kill_first` sends the group a kill before the grace.
    fn retire(&mut self, kill_first: bool) -> Quiescence;
}

/// Starts the process on the owner thread; `None` means a stop came first and
/// nothing was started.
pub(super) type Start = Box<dyn FnOnce(&PrintStop) -> Result<Option<Box<dyn Confined>>> + Send>;

/// Reads the process's stdout to its end.
pub(super) type Collect<T> = Box<dyn FnOnce(Box<dyn Read + Send>) -> Result<T> + Send>;

struct Job<T> {
    start: Start,
    collect: Collect<T>,
    input: Vec<u8>,
    deadline: Instant,
    timeout: Duration,
    stop: PrintStop,
    guard: RunGuard,
    report: mpsc::Sender<Result<()>>,
}

/// Starts the owner thread for one run and waits for its start report: `Ok`
/// once the process is running, or once a stop came before it started (the
/// run then ends as `Stopped`), the start error otherwise. `stop` serves this
/// one run; a handle that already served one is refused.
///
/// The deadline is `timeout` from now. The owner enforces it and the stop
/// handle whether or not anyone waits on the returned handle.
pub(super) fn start_owned<T: Send + 'static>(
    start: Start,
    collect: Collect<T>,
    input: Vec<u8>,
    timeout: Duration,
    stop: PrintStop,
) -> Result<(JoinHandle<AgyRunEnd<T>>, PrintStop)> {
    let guard = stop.begin()?;
    let (report, started) = mpsc::channel();
    let job = Job {
        start,
        collect,
        input,
        deadline: Instant::now() + timeout,
        timeout,
        stop: stop.clone(),
        guard,
        report,
    };
    let owner = std::thread::Builder::new()
        .name("agy-print-owner".to_owned())
        .spawn(move || own(job))
        .context("start the agy owner thread")?;
    match started.recv() {
        Ok(Ok(())) => Ok((owner, stop)),
        Ok(Err(error)) => {
            // Joined so the stop handle is `Done` when the caller sees the error.
            let _ = owner.join();
            Err(error)
        }
        Err(_) => {
            let _ = owner.join();
            Err(anyhow!("the agy run owner ended before it reported"))
        }
    }
}

fn own<T: Send + 'static>(job: Job<T>) -> AgyRunEnd<T> {
    let Job {
        start,
        collect,
        input,
        deadline,
        timeout,
        stop,
        guard: _guard,
        report,
    } = job;
    if stop.is_stopped() {
        let _ = report.send(Ok(()));
        return AgyRunEnd::Stopped;
    }
    let mut confined = match start(&stop) {
        Ok(Some(confined)) => confined,
        Ok(None) => {
            let _ = report.send(Ok(()));
            return AgyRunEnd::Stopped;
        }
        Err(error) => {
            let _ = report.send(Err(error));
            return AgyRunEnd::Exited(Err(anyhow!("the agy run did not start")));
        }
    };
    let pipes = match Pipes::start(confined.take_io(), collect, input) {
        Ok(pipes) => pipes,
        Err(error) => {
            confined.retire(true);
            let _ = report.send(Err(error));
            return AgyRunEnd::Exited(Err(anyhow!("the agy run did not start")));
        }
    };
    let _ = report.send(Ok(()));
    watch(&mut *confined, &stop, (deadline, timeout), pipes)
}

/// The owner loop. Order every tick: the output ended or the leader exited,
/// then a stop, then the deadline.
fn watch<T>(
    confined: &mut dyn Confined,
    stop: &PrintStop,
    (deadline, timeout): (Instant, Duration),
    pipes: Pipes<T>,
) -> AgyRunEnd<T> {
    loop {
        match pipes.stdout.recv_timeout(POLL) {
            Ok(result) => return exited(confined, pipes, Some(result)),
            Err(RecvTimeoutError::Disconnected) => {
                let lost = Err(anyhow!("the agy output reader ended without a result"));
                return exited(confined, pipes, Some(lost));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if confined.exited() {
            return exited(confined, pipes, None);
        }
        if stop.is_stopped() {
            return cut_short(confined, pipes, AgyRunEnd::Stopped);
        }
        if Instant::now() >= deadline {
            return cut_short(confined, pipes, AgyRunEnd::TimedOut { after: timeout });
        }
    }
}

/// Normal teardown, then the collected output. `first` is the output when the
/// reader finished before the leader was seen to exit.
fn exited<T>(
    confined: &mut dyn Confined,
    pipes: Pipes<T>,
    first: Option<Result<T>>,
) -> AgyRunEnd<T> {
    confined.retire(false);
    let join_by = Instant::now() + Duration::from_secs(REAP_GRACE_SECS);
    let result = first.unwrap_or_else(|| match pipes.stdout.recv_timeout(until(join_by)) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(anyhow!("agy output did not close")),
        Err(RecvTimeoutError::Disconnected) => Err(anyhow!("the agy output reader panicked")),
    });
    AgyRunEnd::Exited(result.map_err(|error| {
        let tail = pipes
            .stderr
            .recv_timeout(until(join_by))
            .unwrap_or_default();
        if tail.is_empty() {
            error
        } else {
            error.context(format!("agy stderr: {tail}"))
        }
    }))
}

/// A stop or the deadline: kill first, then the normal teardown; the output is
/// discarded once the readers ended or the join bound passed.
fn cut_short<T>(confined: &mut dyn Confined, pipes: Pipes<T>, end: AgyRunEnd<T>) -> AgyRunEnd<T> {
    confined.retire(true);
    let join_by = Instant::now() + Duration::from_secs(REAP_GRACE_SECS);
    let _ = pipes.stdout.recv_timeout(until(join_by));
    let _ = pipes.stderr.recv_timeout(until(join_by));
    end
}

fn until(instant: Instant) -> Duration {
    instant.saturating_duration_since(Instant::now())
}

/// The channels the output threads answer on. The writer thread is detached:
/// it ends when it has written the input, or when the process dies and the
/// pipe breaks.
struct Pipes<T> {
    stdout: Receiver<Result<T>>,
    stderr: Receiver<String>,
}

impl<T: Send + 'static> Pipes<T> {
    fn start(io: ConfinedIo, collect: Collect<T>, input: Vec<u8>) -> Result<Self> {
        let ConfinedIo {
            stdin,
            stdout,
            stderr,
        } = io;
        let (out_sender, out_receiver) = mpsc::channel();
        spawn_named("agy-print-stdout", move || {
            let _ = out_sender.send(collect(stdout));
        })?;
        let (err_sender, err_receiver) = mpsc::channel();
        spawn_named("agy-print-stderr", move || {
            let _ = err_sender.send(read_tail(stderr, STDERR_TAIL_BYTES));
        })?;
        // A 180 KB prompt is larger than a pipe buffer: the write must not sit
        // on the owner thread.
        spawn_named("agy-print-writer", move || write_input(stdin, &input))?;
        Ok(Self {
            stdout: out_receiver,
            stderr: err_receiver,
        })
    }
}

fn spawn_named(name: &str, body: impl FnOnce() + Send + 'static) -> Result<()> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(body)
        .map(drop)
        .with_context(|| format!("start the {name} thread"))
}

/// Writes `input`, then drops the pipe, which is the EOF agy waits for. A
/// write error means the process is gone; its output says why.
fn write_input(stdin: Option<Box<dyn Write + Send>>, input: &[u8]) {
    if let Some(mut stdin) = stdin {
        let _ = stdin.write_all(input).and_then(|()| stdin.flush());
    }
}

/// The last `cap` bytes of `pipe` as text. Draining to the end keeps the
/// process from blocking on a full pipe.
fn read_tail(mut pipe: impl Read, cap: usize) -> String {
    let mut tail: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                tail.extend_from_slice(&chunk[..read]);
                let excess = tail.len().saturating_sub(cap);
                tail.drain(..excess);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    tail_text(&tail)
}

/// `tail` as trimmed text. A cut at `cap` can start inside a multi-byte
/// character; its remaining bytes are dropped rather than shown as U+FFFD.
fn tail_text(tail: &[u8]) -> String {
    let start = tail
        .iter()
        .position(|byte| byte & 0xC0 != 0x80)
        .unwrap_or(tail.len());
    String::from_utf8_lossy(&tail[start..]).trim().to_owned()
}
