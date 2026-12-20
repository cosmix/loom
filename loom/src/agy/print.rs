//! The confined one-shot agy runner: `agy -p` with the prompt on stdin, inside
//! loom's own OS boundary, bounded by a deadline loom enforces.
//!
//! One owner thread per run creates the run home, starts the proxy, spawns the
//! boundary, watches the deadline and the [`PrintStop`] every 50 ms, tears
//! down, and is the only code that signals or reaps the boundary.

use std::io::{BufReader, Read};
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};

use super::launch::{print_launch, usage_launch};
use super::{agy_model_id, find_agy_path, home, AGY_NOT_SIGNED_IN};
use crate::native_worker::boundary::host_boundary_qualified;
use owner::{start_owned, Collect, Start};
use run::{MakePlan, Plan};

#[path = "print_owner.rs"]
mod owner;
#[path = "print_parse.rs"]
mod parse;
#[path = "print_run.rs"]
mod run;
#[path = "print_stop.rs"]
mod stop;

#[cfg(test)]
#[path = "print_parse_tests.rs"]
mod parse_tests;
#[cfg(test)]
#[path = "print_tests.rs"]
mod tests;

pub use parse::{collect_result_lines, parse_print_outcome, prompt_line};
pub use stop::PrintStop;

/// The longest prompt agy takes: it cut about 108,000 bytes out of a 300,000
/// byte one without saying so.
pub const AGY_PROMPT_MAX_BYTES: usize = 180_000;
/// The longest stdout line the result collector retains.
pub const AGY_RESULT_LINE_MAX: usize = 8 * 1024 * 1024;
/// Why a host without loom's own boundary cannot run agy.
pub const AGY_SANDBOX_REFUSAL: &str =
    "agy needs loom's own sandbox and cannot start inside another one";
/// The most `agy usage --json` may print.
const USAGE_MAX_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct PrintRequest {
    pub prompt: String,
    pub model: String,
    pub effort: String,
    pub cwd: PathBuf,
    pub writable: bool,
    pub extra_env: Vec<(String, String)>,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintStatus {
    Success,
    Error,
}

/// Token counts of one run. `cache_read_tokens` is part of `input_tokens` and
/// `thinking_tokens` part of `output_tokens`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AgyUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub thinking_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_tokens: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrintOutcome {
    pub status: PrintStatus,
    pub response: String,
    pub usage: AgyUsage,
    pub finished_reason: Option<String>,
    pub error: Option<String>,
    pub duration_secs: f64,
}

/// How a run ended. A stop or the deadline never shows as an `Exited` error,
/// so a caller can tell a shutdown from a provider failure.
#[derive(Debug)]
pub enum AgyRunEnd<T> {
    Exited(Result<T>),
    TimedOut { after: Duration },
    Stopped,
}

pub type PrintEnd = AgyRunEnd<PrintOutcome>;

impl<T> AgyRunEnd<T> {
    pub fn into_result(self) -> Result<T> {
        match self {
            Self::Exited(result) => result,
            Self::TimedOut { after } => {
                bail!("agy did not finish within {} s", after.as_secs_f64())
            }
            Self::Stopped => bail!("agy run stopped"),
        }
    }
}

/// A started run. The deadline and a stop act whether or not anyone waits or
/// polls: the owner thread enforces them. A `PrintRun` may move between
/// threads, and dropping it detaches the owner, which still ends the run at
/// its deadline. There is no pid and no cancel: other threads end the run
/// through its [`PrintStop`].
pub struct PrintRun {
    owner: JoinHandle<PrintEnd>,
    stop: PrintStop,
}

impl PrintRun {
    /// The owner thread has ended. Never blocks.
    pub fn is_finished(&self) -> bool {
        self.owner.is_finished()
    }

    /// A clone of the handle the run was started with.
    pub fn stopper(&self) -> PrintStop {
        self.stop.clone()
    }

    pub fn wait(self) -> PrintEnd {
        join_owner(self.owner)
    }
}

fn join_owner<T>(owner: JoinHandle<AgyRunEnd<T>>) -> AgyRunEnd<T> {
    owner
        .join()
        .unwrap_or_else(|_| AgyRunEnd::Exited(Err(anyhow!("agy run owner panicked"))))
}

/// Starts `agy -p` for `request` inside the boundary and returns once the
/// boundary is spawned, the owner's start error, or a run stopped before it
/// spawned (its `wait` gives `Stopped`). Every refusal is this call's `Err`,
/// returned before any thread or directory exists.
///
/// A consumer registers `stop` where its signal handler can reach it BEFORE
/// calling this, so a signal during the spawn is seen by the owner.
pub fn spawn_print(request: &PrintRequest, stop: &PrintStop) -> Result<PrintRun> {
    if request.prompt.len() > AGY_PROMPT_MAX_BYTES {
        bail!(
            "the agy prompt is {} bytes; agy takes at most {AGY_PROMPT_MAX_BYTES}",
            request.prompt.len()
        );
    }
    agy_model_id(&request.model, &request.effort).ok_or_else(|| {
        anyhow!(
            "unknown agy model {:?} at effort {:?}",
            request.model,
            request.effort
        )
    })?;
    let (program, login) = checked_host()?;
    let launch_request = request.clone();
    let make: MakePlan = Box::new(move |run| {
        Ok(Plan {
            worktree: launch_request.cwd.clone(),
            launch: print_launch(program, run, &launch_request)?,
            held: None,
        })
    });
    let collect: Collect<PrintOutcome> = Box::new(collect_outcome);
    let start: Start = Box::new(move |stop| run::start_boundary(stop, &login, make));
    let input = prompt_line(&request.prompt).into_bytes();
    let (owner, stop) = start_owned(start, collect, input, request.timeout, stop.clone())?;
    Ok(PrintRun { owner, stop })
}

/// The outcome of the last result event on `stdout`.
fn collect_outcome(stdout: Box<dyn Read + Send>) -> Result<PrintOutcome> {
    let bytes = collect_result_lines(BufReader::new(stdout)).context("read agy's output")?;
    parse_print_outcome(&bytes)
}

/// [`spawn_print`] with a fresh stop handle, then its end as a result.
pub fn run_print(request: &PrintRequest) -> Result<PrintOutcome> {
    spawn_print(request, &PrintStop::new())?
        .wait()
        .into_result()
}

/// `agy usage --json` inside the boundary, over an empty read-only worktree.
/// `Exited` holds stdout, at most 1 MiB.
pub fn usage_json(timeout: Duration, stop: &PrintStop) -> Result<AgyRunEnd<String>> {
    let (program, login) = checked_host()?;
    let make: MakePlan = Box::new(move |run| {
        let dir = tempfile::tempdir().context("create the empty agy worktree")?;
        let worktree = dir.path().canonicalize()?;
        Ok(Plan {
            worktree,
            launch: usage_launch(program, run),
            held: Some(dir),
        })
    });
    let collect: Collect<String> = Box::new(|stdout| read_text(stdout, USAGE_MAX_BYTES));
    let start: Start = Box::new(move |stop| run::start_boundary(stop, &login, make));
    let (owner, _) = start_owned(start, collect, Vec::new(), timeout, stop.clone())?;
    Ok(join_owner(owner))
}

/// The agy binary, loom's login home, and a host whose boundary qualifies.
fn checked_host() -> Result<(PathBuf, PathBuf)> {
    let program = find_agy_path()?
        .canonicalize()
        .context("resolve the agy binary path")?;
    let login = home::login_home()?;
    if !home::signed_in(&login) {
        bail!(AGY_NOT_SIGNED_IN);
    }
    host_boundary_qualified().map_err(|reason| {
        anyhow!("{AGY_SANDBOX_REFUSAL}; the boundary is unavailable here: {reason}")
    })?;
    Ok((program, login))
}

/// All of `reader` as text, refusing more than `max` bytes; the rest is
/// drained so agy never blocks on a full pipe.
fn read_text(mut reader: impl Read, max: usize) -> Result<String> {
    let mut bytes = Vec::new();
    reader
        .by_ref()
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .context("read agy's output")?;
    if bytes.len() > max {
        let _ = std::io::copy(&mut reader, &mut std::io::sink());
        bail!("agy printed more than 1 MiB");
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
