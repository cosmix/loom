//! Process utilities for loom
//!
//! This module provides common process management functions used across the codebase.

pub mod boot_id;
mod cleanup_deadline;
mod environment;
mod errors;
mod identity;
pub(crate) mod lines;
mod liveness;
#[cfg(target_os = "macos")]
pub(crate) mod macos_procs;
mod owned;
pub mod sign_in;
mod spawn;
mod tail;
pub(crate) use cleanup_deadline::CleanupDeadline;
pub use liveness::{is_process_alive, terminate};
pub(crate) use owned::{
    kill_group, run_bounded_terminating_output, signal_group_id, wait_with_deadline, OwnedProcess,
};
pub use spawn::spawn_retrying_text_busy;
pub(crate) use tail::run_bounded_tail_output;
#[doc(hidden)]
pub mod sandbox_probe;

use anyhow::{Context, Result};
use std::io::Read;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use errors::OUTPUT_LIMIT;
pub use errors::{ProcessOutputLimitError, ProcessTimeoutError};

pub use environment::{
    agent_session_environment_from, apply_stage_environment, apply_stage_environment_from,
    AGENT_SESSION_ENV_NAMES,
};
pub use identity::{
    process_is_zombie, process_start_time, terminate_verified, verify_process_identity,
    IdentityStatus, ProcessIdentity, UnverifiedProcessIdentity,
};

/// Outcome of a subprocess run under a wall-clock bound.
#[derive(Debug)]
pub enum BoundedOutput {
    /// The child exited on its own before the deadline.
    Completed(Output),
    /// The deadline elapsed first; the child was killed and reaped.
    TimedOut,
}

impl BoundedOutput {
    /// The child's output, or `None` if it was killed at the deadline.
    pub fn completed(self) -> Option<Output> {
        match self {
            BoundedOutput::Completed(output) => Some(output),
            BoundedOutput::TimedOut => None,
        }
    }
}

/// Run a command to completion under a wall-clock bound, killing it if the
/// deadline elapses.
///
/// # Why this exists
///
/// The orchestrator's poll loop is single-threaded: it syncs stage state,
/// spawns ready stages, and handles session teardown in one sequence. A
/// subprocess that never returns therefore does not merely fail one
/// operation — it stops *all* orchestration, silently, with no further log
/// output, while the daemon's socket thread keeps answering `loom status`
/// as if everything were healthy.
///
/// Desktop notification is the dangerous case. On macOS `osascript` sends an
/// Apple Event and blocks with no timeout of its own: a TCC Automation
/// prompt (which a detached daemon cannot surface) or an unresponsive app
/// parks the call indefinitely.
///
/// Every external command issued from the orchestrator loop must therefore be
/// bounded. A timed-out teardown is a warning; an unbounded one is a hang.
///
/// # Output size
///
/// stdout/stderr are drained concurrently on dedicated threads while the main
/// thread waits on the child, so output larger than the OS pipe buffer
/// (~64KB) cannot make the child block on write and stall past the deadline.
/// Each stream is captured up to 16 MiB; excess is drained and reported as
/// `ProcessOutputLimitError`, including when the process later times out.
///
/// # Deadline scope
///
/// `timeout` bounds execution. Direct-child exit or timeout retires the owned
/// group immediately; reaping and both pipes then share a one-second cleanup
/// deadline. A successful leader retains its status after descendants are killed.
pub fn run_bounded(command: &mut Command, timeout: Duration) -> Result<BoundedOutput> {
    run_bounded_with(command, timeout, tail::Stdout::Whole, owned::Expiry::Kill)
}

fn run_bounded_with(
    command: &mut Command,
    timeout: Duration,
    stdout: tail::Stdout,
    expiry: owned::Expiry,
) -> Result<BoundedOutput> {
    let overflow = Arc::new(AtomicU8::new(0));
    let result = run_bounded_inner(command, timeout, &overflow, stdout, expiry);
    let streams = overflow.load(Ordering::Relaxed);
    if streams != 0 {
        return Err(ProcessOutputLimitError {
            stream: if streams & 1 != 0 { "stdout" } else { "stderr" },
            limit: OUTPUT_LIMIT,
        }
        .into());
    }
    result
}

fn run_bounded_inner(
    command: &mut Command,
    timeout: Duration,
    overflow: &Arc<AtomicU8>,
    stdout: tail::Stdout,
    expiry: owned::Expiry,
) -> Result<BoundedOutput> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = spawn_retrying_text_busy(command)
        .with_context(|| format!("Failed to spawn {:?}", command.get_program()))?;

    let mut child = OwnedProcess::new(child);
    let (stdout_reader, stderr_reader) = start_readers(child.child(), command, overflow, stdout)?;

    match child
        .wait(timeout)
        .with_context(|| format!("Failed to wait for {:?}", command.get_program()))?
    {
        Some(status) => {
            let group = child.child().id();
            let mut deadline = CleanupDeadline::new(child.retire(), group);
            collect_output(status, stdout_reader, stderr_reader, &mut deadline, command)
        }
        None => {
            let deadline = child.expire(expiry);
            for reader in [&stdout_reader, &stderr_reader] {
                let _ = recv_stream(reader, deadline.saturating_duration_since(Instant::now()));
            }
            Ok(BoundedOutput::TimedOut)
        }
    }
}

/// A reader thread's eventual result, or `None` if its pipe was never
/// attached (see [`drain`]).
type ReaderHandle = Option<Receiver<std::io::Result<Vec<u8>>>>;

/// Start the stdout/stderr reader threads for an already-spawned `child`.
///
/// If the OS refuses to create a reader thread (`RLIMIT_NPROC`, memory
/// pressure), the child is already running with nothing left to drain its
/// pipes: kill its process group before returning `Err` so the failure
/// cannot leave an orphaned, unbounded process behind.
fn start_readers(
    child: &mut Child,
    command: &Command,
    overflow: &Arc<AtomicU8>,
    stdout: tail::Stdout,
) -> Result<(ReaderHandle, ReaderHandle)> {
    let stdout = match stdout {
        tail::Stdout::Whole => drain(child.stdout.take(), Arc::clone(overflow), 1),
        tail::Stdout::Tail => tail::drain_tail(child.stdout.take()),
    };
    let stdout = match stdout {
        Ok(reader) => reader,
        Err(error) => return Err(reader_spawn_failed("stdout", error, command)),
    };
    let stderr = match drain(child.stderr.take(), Arc::clone(overflow), 2) {
        Ok(reader) => reader,
        Err(error) => return Err(reader_spawn_failed("stderr", error, command)),
    };
    Ok((stdout, stderr))
}

fn reader_spawn_failed(stream: &str, error: std::io::Error, command: &Command) -> anyhow::Error {
    anyhow::Error::new(error).context(format!(
        "Failed to start {stream} reader for {:?}",
        command.get_program()
    ))
}

/// Spawn a named thread that reads `pipe` to completion and sends the result
/// down a channel, or return `Ok(None)` if the pipe was never attached.
/// `Err` only when the OS refuses to create the thread.
fn drain<R: Read + Send + 'static>(
    pipe: Option<R>,
    overflow: Arc<AtomicU8>,
    stream: u8,
) -> std::io::Result<ReaderHandle> {
    let Some(mut pipe) = pipe else {
        return Ok(None);
    };
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("loom-process-reader".to_string())
        .spawn(move || {
            let mut buf = Vec::new();
            let result = (|| {
                let mut chunk = [0u8; 8192];
                loop {
                    let n = pipe.read(&mut chunk)?;
                    if n == 0 {
                        break;
                    }
                    let keep = n.min(OUTPUT_LIMIT - buf.len());
                    buf.extend_from_slice(&chunk[..keep]);
                    if keep < n {
                        overflow.fetch_or(stream, Ordering::Relaxed);
                    }
                }
                Ok(buf)
            })();
            let _ = tx.send(result);
        })?;
    Ok(Some(rx))
}

/// Receive both pipes against the same retirement deadline.
fn collect_output(
    status: ExitStatus,
    stdout_reader: ReaderHandle,
    stderr_reader: ReaderHandle,
    deadline: &mut CleanupDeadline,
    command: &Command,
) -> Result<BoundedOutput> {
    let stdout = recv_cleanup(&stdout_reader, deadline);
    let stderr = recv_cleanup(&stderr_reader, deadline);
    if let (Some(stdout), Some(stderr)) = (stdout, stderr) {
        return finish_output(status, stdout, stderr, command).map(BoundedOutput::Completed);
    }
    Ok(BoundedOutput::TimedOut)
}

/// Receive one reader's result within `deadline`, or `None` if it hasn't
/// delivered yet. A missing `receiver` (pipe never attached) resolves
/// immediately to empty output, matching the pre-channel `drain` behavior.
fn recv_stream(receiver: &ReaderHandle, deadline: Duration) -> Option<std::io::Result<Vec<u8>>> {
    let Some(receiver) = receiver else {
        return Some(Ok(Vec::new()));
    };
    received(receiver.recv_timeout(deadline))
}

/// [`recv_stream`] by a retired child's [`CleanupDeadline`].
fn recv_cleanup(
    receiver: &ReaderHandle,
    deadline: &mut CleanupDeadline,
) -> Option<std::io::Result<Vec<u8>>> {
    let Some(receiver) = receiver else {
        return Some(Ok(Vec::new()));
    };
    received(deadline.recv(receiver))
}

fn received(
    result: Result<std::io::Result<Vec<u8>>, mpsc::RecvTimeoutError>,
) -> Option<std::io::Result<Vec<u8>>> {
    match result {
        Ok(result) => Some(result),
        Err(mpsc::RecvTimeoutError::Timeout) => None,
        Err(mpsc::RecvTimeoutError::Disconnected) => Some(Err(std::io::Error::other(
            "reader thread exited without sending a result (likely panicked)",
        ))),
    }
}

/// Turn the two receive results into `Output`, converting a reader I/O error
/// into a contextual error naming `command`'s program and stream.
fn finish_output(
    status: ExitStatus,
    stdout: std::io::Result<Vec<u8>>,
    stderr: std::io::Result<Vec<u8>>,
    command: &Command,
) -> Result<Output> {
    let stdout =
        stdout.with_context(|| format!("Failed to read stdout of {:?}", command.get_program()))?;
    let stderr =
        stderr.with_context(|| format!("Failed to read stderr of {:?}", command.get_program()))?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Run a command under a deadline and turn expiry into a typed error.
pub fn run_bounded_output(
    command: &mut Command,
    timeout: Duration,
    operation: impl Into<String>,
) -> Result<Output> {
    let operation = operation.into();
    match run_bounded(command, timeout)? {
        BoundedOutput::Completed(output) => Ok(output),
        BoundedOutput::TimedOut => Err(ProcessTimeoutError::new(operation, timeout).into()),
    }
}

#[cfg(test)]
mod group_contract_tests;
#[cfg(test)]
mod sandbox_probe_contract_tests;
#[cfg(test)]
mod sign_in_contract_tests;
#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
pub(crate) mod lifecycle_tests;
