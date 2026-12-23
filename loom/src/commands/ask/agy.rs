//! The agy lane of `loom ask`: the assembled payload as one read-only print
//! run inside loom's own boundary, in a fresh empty directory.

use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};

use super::backend::{printable, WorkerReply};
use super::run;
use crate::agy::print::{
    AgyRunEnd, PrintOutcome, PrintRequest, PrintStatus, PrintStop, AGY_PROMPT_MAX_BYTES,
};
use crate::agy::AGY_NOT_SIGNED_IN;
use crate::pressure::agy_env;
use crate::pressure::agy_review::AgySpawn;

/// Reasoning effort of every agy answer; `loom ask` has no configuration key for it.
pub(super) const ASK_AGY_EFFORT: &str = "low";

/// How long a Ctrl-C waits for the boundary to be torn down.
const STOP_WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(100);

/// Map one finished run to a reply. `input_tokens` of agy already holds the
/// cached read, so it is taken out once.
pub(super) fn reply(outcome: &PrintOutcome) -> Result<WorkerReply> {
    if outcome.status == PrintStatus::Error {
        let detail = outcome
            .error
            .as_deref()
            .or(outcome.finished_reason.as_deref())
            .unwrap_or("no reason given");
        bail!(
            "agy failed: {}",
            crate::context::untrusted::inline_safe(detail)
        );
    }
    let answer = printable(&outcome.response);
    if answer.trim().is_empty() {
        bail!("worker output has no agent message");
    }
    let usage = &outcome.usage;
    let cache_read = usage.cache_read_tokens.min(usage.input_tokens);
    Ok(WorkerReply {
        answer,
        input_tokens: usage.input_tokens - cache_read,
        cache_read_tokens: cache_read,
        cache_write_tokens: 0,
        output_tokens: usage.output_tokens,
        latency_ms: (outcome.duration_secs * 1000.0).round().max(0.0) as u64,
    })
}

pub(super) fn ask(payload: String, model: &str, timeout: Duration) -> Result<WorkerReply> {
    ask_with(
        agy_env::agy_spawn(),
        &run::interrupted,
        payload,
        model,
        timeout,
    )
}

/// A fresh scratch directory under `parent` and its canonical path. The boundary refuses a
/// working directory that is not canonical (macOS temp directories are links).
pub(super) fn scratch_dir(parent: &Path) -> Result<(tempfile::TempDir, std::path::PathBuf)> {
    let scratch = tempfile::tempdir_in(parent)
        .map_err(|error| anyhow::anyhow!("failed to create the worker's directory: {error}"))?;
    let cwd = scratch
        .path()
        .canonicalize()
        .context("failed to resolve the worker's directory")?;
    Ok((scratch, cwd))
}

pub(super) fn ask_with(
    spawn: AgySpawn,
    interrupted: &dyn Fn() -> bool,
    payload: String,
    model: &str,
    timeout: Duration,
) -> Result<WorkerReply> {
    if payload.len() > AGY_PROMPT_MAX_BYTES {
        bail!(
            "the question and documents are {} bytes; agy accepts at most {AGY_PROMPT_MAX_BYTES}; \
             pass fewer or smaller documents",
            payload.len()
        );
    }
    if interrupted() {
        bail!("interrupted");
    }
    // Held until the run has ended: the boundary's working directory.
    let (scratch, cwd) = scratch_dir(&std::env::temp_dir())?;
    let request = PrintRequest {
        prompt: payload,
        model: model.to_owned(),
        effort: ASK_AGY_EFFORT.to_owned(),
        cwd,
        writable: false,
        extra_env: Vec::new(),
        timeout,
    };
    let stop = PrintStop::new();
    let process = spawn(&request, &stop).map_err(explain_session_login)?;
    while !process.is_finished() {
        if interrupted() {
            stop.stop_and_wait(STOP_WAIT);
            bail!("interrupted");
        }
        std::thread::sleep(POLL);
    }
    let end = process.wait();
    drop(scratch);
    match end {
        AgyRunEnd::Exited(outcome) => reply(&outcome?),
        AgyRunEnd::TimedOut { after } => bail!("worker timed out after {} s", after.as_secs()),
        AgyRunEnd::Stopped => bail!("interrupted"),
    }
}

/// Loom sessions deny the agy tree by design, so a missing login there has a
/// different remedy than it does at a terminal.
fn explain_session_login(error: anyhow::Error) -> anyhow::Error {
    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.trim().is_empty());
    if (set("LOOM_SESSION_ID") || set("LOOM_STAGE_ID"))
        && format!("{error:#}").contains(AGY_NOT_SIGNED_IN)
    {
        return anyhow::anyhow!("{error:#} (loom sessions cannot read loom's agy login)");
    }
    error
}
