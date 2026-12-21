//! `loom stage verdict <stage-id> --wait <secs>`: a stage session that filed
//! disputes blocks here until the daemon has applied every verdict and resumed
//! it in place.
//!
//! The command reads stage, dispute, freeze and subagent files, never the
//! daemon socket, and writes only in the session's scratch directory: the
//! verdict-wait lease the daemon probes, and the round file.

mod disputes;
mod filings;
#[cfg(test)]
mod filings_tests;
mod held;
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

use self::disputes::{
    crashed_filings, dispute_lock, early_refusal, is_held_completion, open_dispute_ids,
    with_refusals,
};
use self::filings::{check_filings, FilingCheck, RecordedRefusal};
use self::round::Round;
use crate::commands::common::resolve_work_dir;
use crate::fs::stage_store::load_stage;
use crate::fs::verdict_wait_lease::VerdictWaitLease;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::unapplied_dispute_count;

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

/// What the stage file and dispute directory say right now.
enum Observation {
    Resumed(Box<Stage>),
    Retired(String),
    Waiting,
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
    let mut refused = check.refused;
    let outcome = match wait_loop(request, &mut round, &crashed, &mut refused, now, sleep)? {
        Some(outcome) => outcome,
        None => at_deadline(
            request,
            &mut round,
            lease,
            handshake,
            &crashed,
            &mut refused,
        )?,
    };
    Ok(with_refusals(outcome, &refused))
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
    let early = early_refusal(
        request,
        round,
        stage,
        crashed,
        check,
        had_round_file,
        filings_changed,
    )?;
    Ok(early
        .or_else(|| report::worker_refusal(request))
        .map(WaitOutcome::Refused))
}

fn acquire_lease(request: &WaitRequest<'_>) -> std::result::Result<VerdictWaitLease, String> {
    VerdictWaitLease::acquire(request.scratch_dir, request.stage_id, request.session_id)
        .map_err(|error| format!("refused: {error:#}; run this again once that is cleared"))
}

/// The settled outcome, or `None` once the timeout has passed.
fn wait_loop(
    request: &WaitRequest<'_>,
    round: &mut Round,
    crashed: &[u32],
    refused: &mut Vec<RecordedRefusal>,
    now: &mut dyn FnMut() -> Instant,
    sleep: &mut dyn FnMut(Duration),
) -> Result<Option<WaitOutcome>> {
    let deadline = now() + request.timeout;
    loop {
        if let Some(outcome) = settled(request, round, crashed, refused)? {
            return Ok(Some(outcome));
        }
        let current = now();
        if current >= deadline {
            break;
        }
        sleep(POLL_INTERVAL.min(deadline - current));
    }
    Ok(None)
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

fn observe(request: &WaitRequest<'_>, crashed: &[u32], in_flight: bool) -> Result<Observation> {
    let unapplied = unapplied_dispute_count(request.work_dir, &load(request)?);
    // Read again after counting: the status judged must be no older than the
    // count, or an apply between the two would read as a held completion.
    let stage = load(request)?;
    if stage.session.as_deref() != Some(request.session_id) {
        return Ok(Observation::Retired(
            "the daemon released this session".to_string(),
        ));
    }
    Ok(match stage.status {
        // A filing in flight has written its request and not yet published it,
        // so the count skips it as orphaned. Listed after the stage load; a
        // request a crashed filing left is in `crashed` and does not count.
        StageStatus::Executing
            if !in_flight && unapplied == 0 && open_dispute_ids(request, crashed).is_empty() =>
        {
            Observation::Resumed(Box::new(stage))
        }
        StageStatus::Completed => Observation::Retired(
            "the daemon's completion run passed and completed the stage; end your turn, and the \
             daemon ends this session"
                .to_string(),
        ),
        StageStatus::Executing | StageStatus::NeedsAdjudication => Observation::Waiting,
        status => Observation::Retired(format!("the stage is {status}")),
    })
}

/// The final outcome when the wait is over, with the round ended;
/// `None` while a verdict is still outstanding.
fn settled(
    request: &WaitRequest<'_>,
    round: &mut Round,
    crashed: &[u32],
    refused: &mut Vec<RecordedRefusal>,
) -> Result<Option<WaitOutcome>> {
    let stage = load(request)?;
    let before_filings = round.filings().len();
    let before_disputes = round.ids().len();
    let check = check_filings(request, round, &stage)?;
    let changed = round.filings().len() != before_filings || round.ids().len() != before_disputes;
    refused.extend(check.refused);
    let outcome = match observe(request, crashed, !check.in_flight.is_empty())? {
        Observation::Resumed(stage) => {
            WaitOutcome::Resumed(report::resumed(request.work_dir, &stage, &round.ids()))
        }
        Observation::Retired(reason) => WaitOutcome::Retired(report::retired(
            request.work_dir,
            request.stage_id,
            &round.ids(),
            &reason,
        )),
        Observation::Waiting => {
            if round.add(open_dispute_ids(request, crashed)) || changed {
                round.save()?;
            }
            return Ok(None);
        }
    };
    round.finish()?;
    Ok(Some(outcome))
}

/// Gives the lease up. Under the stage dispute lock the daemon either saw the
/// lease and resumes (reported here) or sees none and retires, and an
/// undecided stage reports pending. When the lock stays held past `handshake`,
/// the daemon may be applying a verdict after it saw the lease: the stage is
/// read once more after the timeout, and an undecided one reports busy, which
/// tells the session to run the command again at once.
fn at_deadline(
    request: &WaitRequest<'_>,
    round: &mut Round,
    lease: VerdictWaitLease,
    handshake: Duration,
    crashed: &[u32],
    refused: &mut Vec<RecordedRefusal>,
) -> Result<WaitOutcome> {
    let lock = dispute_lock(request, handshake).inspect_err(|error| {
        tracing::warn!("verdict wait ends without the dispute lock: {error:#}")
    });
    if let Some(outcome) = settled(request, round, crashed, refused)? {
        return Ok(outcome);
    }
    drop(lease);
    let (stage_id, secs) = (request.stage_id, request.timeout.as_secs());
    if lock.is_err() {
        return Ok(WaitOutcome::Busy(report::busy(stage_id, secs)));
    }
    let text = if is_held_completion(request)? {
        held::completion_pending(request.work_dir, stage_id, secs)
    } else {
        report::pending(request.work_dir, stage_id, &round.ids(), secs)
    };
    Ok(WaitOutcome::Pending(text))
}
