//! Test seam over [`super`]: a thread-local replacement of the agy lane, the agy spawn
//! function and the Codex lookup, a recording spawn, and the child-process helpers that let a
//! test run a command which installs a signal handler outside the test process.

use std::cell::Cell;
use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;

use anyhow::Result;

use crate::agy::print::{
    AgyRunEnd, AgyUsage, PrintEnd, PrintOutcome, PrintRequest, PrintStatus, PrintStop,
};
use crate::agy::AgyLane;
use crate::pressure::agy_review::{AgyProcess, AgySpawn};
use crate::pressure::{CodexAvailability, MissingCodex};

/// Set in a child started by [`run_in_child`] to name the case the child runs.
pub(crate) const CASE_ENV: &str = "LOOM_TEST_AGY_CASE";
/// The file [`recording_spawn`] appends each request to.
pub(crate) const CAPTURE_ENV: &str = "LOOM_TEST_AGY_CAPTURE";
/// The plan invocation [`recording_spawn`] looks for in the prompt.
pub(crate) const PLAN_ENV: &str = "LOOM_TEST_AGY_PLAN";
/// The answer of the run [`recording_spawn`] returns.
pub(crate) const ANSWER_ENV: &str = "LOOM_TEST_AGY_ANSWER";

#[derive(Clone, Copy)]
pub(super) struct Seam {
    pub(super) lane: fn() -> AgyLane,
    pub(super) spawn: AgySpawn,
    pub(super) codex: fn() -> CodexAvailability,
}

thread_local! {
    static SEAM: Cell<Option<Seam>> = const { Cell::new(None) };
}

/// The seam installed on this thread, if any.
pub(super) fn current() -> Option<Seam> {
    SEAM.with(Cell::get)
}

/// Restores the previous seam of its thread when dropped.
pub(crate) struct Installed {
    previous: Option<Seam>,
}

impl Drop for Installed {
    fn drop(&mut self) {
        SEAM.with(|seam| seam.set(self.previous));
    }
}

/// Replace the agy lane, the agy spawn and the Codex lookup on this thread until the
/// returned guard drops.
#[must_use = "the seam is removed when the guard drops"]
pub(crate) fn install(
    lane: fn() -> AgyLane,
    spawn: AgySpawn,
    codex: fn() -> CodexAvailability,
) -> Installed {
    let previous = SEAM.with(|seam| seam.replace(Some(Seam { lane, spawn, codex })));
    Installed { previous }
}

/// A host whose agy lane is available.
pub(crate) fn native() -> AgyLane {
    AgyLane::Native
}

/// A host without Codex.
pub(crate) fn no_codex() -> CodexAvailability {
    CodexAvailability::Missing(MissingCodex::Binary)
}

/// A run that has already ended with its outcome.
struct Finished(PrintOutcome);

impl AgyProcess for Finished {
    fn is_finished(&self) -> bool {
        true
    }

    fn wait(self: Box<Self>) -> PrintEnd {
        AgyRunEnd::Exited(Ok(self.0))
    }
}

/// Append the request to the file named by [`CAPTURE_ENV`] and return a run that already
/// ended with Success and the answer in [`ANSWER_ENV`] (default "1. a finding").
pub(crate) fn recording_spawn(
    request: &PrintRequest,
    _stop: &PrintStop,
) -> Result<Box<dyn AgyProcess>> {
    if let Some(capture) = std::env::var_os(CAPTURE_ENV) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(capture)?;
        file.write_all(capture_entry(request)?.as_bytes())?;
    }
    let response = std::env::var(ANSWER_ENV).unwrap_or_else(|_| "1. a finding".to_owned());
    Ok(Box::new(Finished(PrintOutcome {
        status: PrintStatus::Success,
        response,
        usage: AgyUsage::default(),
        finished_reason: None,
        error: None,
        duration_secs: 0.0,
    })))
}

fn capture_entry(request: &PrintRequest) -> Result<String> {
    let entries = std::fs::read_dir(&request.cwd)?.count();
    let has_plan = std::env::var(PLAN_ENV)
        .map(|plan| request.prompt.contains(&plan))
        .unwrap_or(false);
    Ok(format!(
        "model={}\neffort={}\nwritable={}\ncwd={}\ncwd_entries={entries}\nprompt_has_plan={has_plan}\n--\n",
        request.model,
        request.effort,
        request.writable,
        request.cwd.display()
    ))
}

/// Re-run this test binary for the one test at `test` (its full path), with `envs` added and
/// `cwd` as the working directory, and return its output.
pub(crate) fn run_in_child(
    test: &str,
    envs: &[(&str, &OsStr)],
    cwd: &Path,
) -> std::process::Output {
    let exe = std::env::current_exe().expect("the test binary path");
    std::process::Command::new(exe)
        .args(["--exact", test, "--nocapture"])
        .envs(envs.iter().copied())
        .current_dir(cwd)
        .output()
        .expect("run the test binary in a child")
}

/// Child side: parse `argv` as a loom command line, dispatch it, and exit 0 on success or
/// print the error to stderr and exit 1.
pub(crate) fn dispatch_and_exit(argv: &[&str]) -> ! {
    use clap::Parser;

    let result = crate::cli::Cli::try_parse_from(argv)
        .map_err(anyhow::Error::from)
        .and_then(|cli| crate::cli::dispatch(cli.command));
    let _ = std::io::stdout().flush();
    match result {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            eprintln!("{error:#}");
            std::process::exit(1)
        }
    }
}
