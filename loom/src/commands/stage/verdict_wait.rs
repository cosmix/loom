//! `loom stage verdict <stage-id> --wait <secs>`: a stage session that filed
//! disputes blocks here until the daemon has applied every verdict and resumed
//! it in place.
//!
//! The command reads stage, dispute, freeze and subagent files, never the
//! daemon socket, and writes only in the session's scratch directory: the
//! verdict-wait lease the daemon probes, and the round file.

mod amended;
mod disputes;
mod filings;
#[cfg(test)]
mod filings_tests;
mod held;
mod polling;
mod refusals;
mod refused_filing;
mod report;
mod round;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use self::disputes::{crashed_filings, early_refusal, open_dispute_ids, with_refusals};
use self::filings::{check_filings, FilingCheck, LedgerFailures};
use self::polling::Wait;
use self::round::Round;
use crate::commands::common::resolve_work_dir;
use crate::fs::stage_store::load_stage;
use crate::fs::verdict_wait_lease::VerdictWaitLease;
use crate::models::stage::Stage;

pub(crate) use filings::has_filing_in_flight;
pub(super) use filings::record_filing;

pub(crate) use crate::models::constants::MAX_VERDICT_WAIT_SECS;
pub(crate) const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// How long the deadline handshake waits for the daemon to finish an apply.
pub(crate) const HANDSHAKE_LIMIT: Duration = Duration::from_secs(20);

pub(crate) struct WaitRequest<'a> {
    /// The canonical state directory.
    pub work_dir: &'a Path,
    /// `$LOOM_SCRATCH_DIR`.
    pub scratch_dir: &'a Path,
    pub stage_id: &'a str,
    pub session_id: &'a str,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WaitOutcome {
    /// The stage is `Executing` with this session again.
    Resumed(String),
    /// The deadline passed; the caller runs the command again.
    Pending(String),
    /// The deadline passed while the dispute lock stayed held; the caller runs
    /// the command again at once.
    Busy(String),
    /// The daemon is retiring, or has retired, this session.
    Retired(String),
    /// Nothing was waited for.
    Refused(String),
}

impl WaitOutcome {
    fn text(&self) -> &str {
        match self {
            Self::Resumed(text)
            | Self::Pending(text)
            | Self::Busy(text)
            | Self::Retired(text)
            | Self::Refused(text) => text,
        }
    }
}

/// CLI entry: prints the outcome and exits 2 on a refusal.
pub fn verdict_wait(stage_id: String, wait_secs: u64) -> Result<()> {
    let environment = session_environment(
        &stage_id,
        std::env::var_os("LOOM_SESSION_ID"),
        std::env::var_os("LOOM_SCRATCH_DIR"),
        std::env::var_os("LOOM_STAGE_ID"),
    );
    let outcome = match environment {
        Ok((session_id, scratch_dir)) => {
            wait_in_workspace(&stage_id, &session_id, &scratch_dir, wait_secs)?
        }
        Err(refusal) => WaitOutcome::Refused(refusal),
    };
    println!("{}", outcome.text());
    if matches!(outcome, WaitOutcome::Refused(_)) {
        std::process::exit(2);
    }
    Ok(())
}

/// The session id and scratch directory of the calling stage session, or the
/// refusal text. Reads no environment itself.
fn session_environment(
    stage_id: &str,
    session_id: Option<OsString>,
    scratch_dir: Option<OsString>,
    env_stage_id: Option<OsString>,
) -> std::result::Result<(String, PathBuf), String> {
    let session_id = session_id
        .and_then(|value| value.into_string().ok())
        .filter(|value| !value.is_empty());
    let scratch_dir = scratch_dir.filter(|value| !value.is_empty());
    let (Some(session_id), Some(scratch_dir)) = (session_id, scratch_dir) else {
        return Err(
            "refused: LOOM_SESSION_ID and LOOM_SCRATCH_DIR are not both set; \
                    run this from the stage session"
                .to_string(),
        );
    };
    match env_stage_id.filter(|value| !value.is_empty()) {
        Some(own) if own != stage_id => Err(format!(
            "refused: this session works stage {}, not {stage_id}; run this from the stage \
             session of {stage_id}",
            own.to_string_lossy()
        )),
        _ => Ok((session_id, PathBuf::from(scratch_dir))),
    }
}

fn wait_in_workspace(
    stage_id: &str,
    session_id: &str,
    scratch_dir: &Path,
    wait_secs: u64,
) -> Result<WaitOutcome> {
    let work_dir = resolve_work_dir()?;
    // In a stage worktree `.loom/work` is a symlink to the main repository's
    // state directory, and the reads below refuse to follow symlinks.
    let root = work_dir
        .root()
        .canonicalize()
        .with_context(|| format!("failed to resolve {}", work_dir.root().display()))?;
    let request = WaitRequest {
        work_dir: &root,
        scratch_dir,
        stage_id,
        session_id,
        timeout: Duration::from_secs(wait_secs.min(MAX_VERDICT_WAIT_SECS)),
    };
    run_wait(&request, &mut Instant::now, &mut std::thread::sleep)
}

pub(crate) fn run_wait(
    request: &WaitRequest<'_>,
    now: &mut dyn FnMut() -> Instant,
    sleep: &mut dyn FnMut(Duration),
) -> Result<WaitOutcome> {
    run_wait_within(request, HANDSHAKE_LIMIT, now, sleep)
}

/// [`run_wait`] trying for the stage dispute lock for at most `handshake`.
fn run_wait_within(
    request: &WaitRequest<'_>,
    handshake: Duration,
    now: &mut dyn FnMut() -> Instant,
    sleep: &mut dyn FnMut(Duration),
) -> Result<WaitOutcome> {
    if let Some(refusal) = session_refusal(request)? {
        return Ok(WaitOutcome::Refused(refusal));
    }
    let had_round_file = request.scratch_dir.join(round::ROUND_FILE).exists();
    let mut round = Round::load_or_new(request.scratch_dir, request.stage_id, request.session_id)?;
    let crashed = crashed_filings(request, handshake)?;
    round.add(open_dispute_ids(request, &crashed));
    let stage = load(request)?;
    let before_filings = round.filings().len();
    let check = check_filings(request, &mut round, &stage)?;
    let filings_changed = round.filings().len() != before_filings;
    if let Some(outcome) = before_wait(
        request,
        &round,
        &stage,
        &crashed,
        &check,
        (had_round_file, filings_changed),
    )? {
        return Ok(outcome);
    }
    let lease = match acquire_lease(request) {
        Ok(lease) => lease,
        Err(refusal) => return Ok(WaitOutcome::Refused(refusal)),
    };
    round.save()?;
    let mut ledger = LedgerFailures::default();
    ledger.record(&check.unreadable);
    let mut wait = Wait {
        request,
        handshake,
        round,
        crashed,
        refused: check.refused,
        ledger,
    };
    let outcome = wait.run(lease, now, sleep)?;
    Ok(with_refusals(outcome, &wait.refused))
}

/// The outcome that ends the call before any wait: a filing the orchestrator
/// has not relayed yet (`Pending`), then a refusal. `None` lets the wait begin.
fn before_wait(
    request: &WaitRequest<'_>,
    round: &Round,
    stage: &Stage,
    crashed: &[u32],
    check: &FilingCheck,
    (had_round_file, filings_changed): (bool, bool),
) -> Result<Option<WaitOutcome>> {
    if !check.not_relayed.is_empty() {
        round.save()?;
        let text = refusals::not_relayed(request.stage_id, &check.not_relayed);
        return Ok(Some(with_refusals(
            WaitOutcome::Pending(text),
            &check.refused,
        )));
    }
    // `worker_refusal` comes after the open-dispute check: a session with
    // nothing to wait for must never be told to end its turn and wait.
    let early = early_refusal(request, round, stage, crashed, check, had_round_file);
    if early.is_some() && (!check.refused.is_empty() || filings_changed) {
        round.save()?;
    }
    Ok(early
        .or_else(|| report::worker_refusal(request))
        .map(WaitOutcome::Refused))
}

fn acquire_lease(request: &WaitRequest<'_>) -> std::result::Result<VerdictWaitLease, String> {
    VerdictWaitLease::acquire(request.scratch_dir, request.stage_id, request.session_id)
        .map_err(|error| format!("refused: {error:#}; run this again once that is cleared"))
}

/// Why this session may not wait: the stage names another session.
fn session_refusal(request: &WaitRequest<'_>) -> Result<Option<String>> {
    let stage = load(request)?;
    Ok(
        (stage.session.as_deref() != Some(request.session_id)).then(|| {
            format!(
                "refused: stage {} does not name session {}; run this from the stage session that \
             filed the dispute",
                request.stage_id, request.session_id
            )
        }),
    )
}

fn load(request: &WaitRequest<'_>) -> Result<Stage> {
    load_stage(request.stage_id, request.work_dir)
        .with_context(|| format!("failed to read stage {}", request.stage_id))
}
