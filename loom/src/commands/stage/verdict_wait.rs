//! `loom stage verdict <stage-id> --wait <secs>`: a stage session that filed
//! disputes blocks here until the daemon has applied every verdict and resumed
//! it in place.
//!
//! The command reads stage, dispute, freeze and subagent files, never the
//! daemon socket, and writes only in the session's scratch directory: the
//! verdict-wait lease the daemon probes, and the round file.

mod report;
mod round;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use self::round::Round;
use crate::commands::common::resolve_work_dir;
use crate::commands::verify::unreturned_workers;
use crate::fs::dispute_lock::lock_stage_dispute_dir_for_session;
use crate::fs::stage_store::load_stage;
use crate::fs::verdict_wait_lease::VerdictWaitLease;
use crate::models::dispute::{applied_marker, dispute_dir, request_file};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::{dispute_ids, is_closed, unapplied_dispute_count};
use crate::orchestrator::Orchestrator;
use crate::subagent_lifecycle::store::ChildDisposition;

/// The longest one call waits. A session's shell tool ends a command at
/// 600 s, and a killed command skips the deadline handshake.
pub(crate) const MAX_VERDICT_WAIT_SECS: u64 = 540;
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
    if let Some(refusal) = refusal(request)? {
        return Ok(WaitOutcome::Refused(refusal));
    }
    let mut round = Round::load_or_new(request.scratch_dir, request.stage_id, request.session_id)?;
    let crashed = crashed_filings(request, handshake)?;
    round.add(open_dispute_ids(request, &crashed));
    if round.is_empty() && load(request)?.status == StageStatus::Executing {
        return Ok(WaitOutcome::Refused(report::no_open_dispute(
            request.stage_id,
            &crashed,
        )));
    }
    let lease = match VerdictWaitLease::acquire(
        request.scratch_dir,
        request.stage_id,
        request.session_id,
    ) {
        Ok(lease) => lease,
        Err(error) => {
            return Ok(WaitOutcome::Refused(format!(
                "refused: {error:#}; run this again once that is cleared"
            )))
        }
    };
    round.save()?;
    let deadline = now() + request.timeout;
    loop {
        if let Some(outcome) = settled(request, &mut round, &crashed)? {
            return Ok(outcome);
        }
        let current = now();
        if current >= deadline {
            break;
        }
        sleep(POLL_INTERVAL.min(deadline - current));
    }
    at_deadline(request, &mut round, lease, handshake, &crashed)
}

/// Why this session may not wait, checked before any lease is taken.
fn refusal(request: &WaitRequest<'_>) -> Result<Option<String>> {
    let stage = load(request)?;
    if stage.session.as_deref() != Some(request.session_id) {
        return Ok(Some(format!(
            "refused: stage {} does not name session {}; run this from the stage session that \
             filed the dispute",
            request.stage_id, request.session_id
        )));
    }
    Ok(worker_out(request).map(|out| {
        format!(
            "refused: {out}; wait for every worker with `loom subagents watch`, then run this \
             again. If it has in fact returned, end your turn: the daemon replaces this session \
             at the verdict"
        )
    }))
}

/// What is still out of this session's workers, or `None` when nothing is.
///
/// The lifecycle journal records a Claude subagent only when it stops, so
/// `session_child_disposition_in` cannot see one that is still working; the
/// start ledger can. This is the evidence `loom check` refuses on, except that
/// a reviewer counts here too, because the session is about to block.
fn worker_out(request: &WaitRequest<'_>) -> Option<String> {
    let (work_dir, stage_id, session_id) = (request.work_dir, request.stage_id, request.session_id);
    let subagents: Vec<String> = unreturned_workers(work_dir, stage_id, session_id)
        .into_iter()
        .map(|(agent_type, agent_id)| format!("{agent_type} {agent_id}"))
        .collect();
    if !subagents.is_empty() {
        return Some(format!(
            "a worker of this session is still out ({})",
            subagents.join(", ")
        ));
    }
    match Orchestrator::session_child_disposition_in(work_dir, stage_id, session_id) {
        ChildDisposition::NoChildren => None,
        ChildDisposition::Active => Some("a worker of this session is still out".to_string()),
        ChildDisposition::Unknown(reason) => Some(format!(
            "whether a worker of this session is still out is unknown ({reason})"
        )),
    }
}

fn load(request: &WaitRequest<'_>) -> Result<Stage> {
    load_stage(request.stage_id, request.work_dir)
        .with_context(|| format!("failed to read stage {}", request.stage_id))
}

/// Disputes of the stage that are filed, not closed, not applied and not left
/// by a `crashed` filing.
fn open_dispute_ids(request: &WaitRequest<'_>, crashed: &[u32]) -> Vec<u32> {
    let root = request.work_dir.join("disputes");
    let stage_id = request.stage_id;
    dispute_ids(&root.join(stage_id))
        .into_iter()
        .filter(|id| {
            !crashed.contains(id)
                && request_file(&root, stage_id, *id).exists()
                && !is_closed(&dispute_dir(&root, stage_id, *id))
                && !applied_marker(&root, stage_id, *id).exists()
        })
        .collect()
}

/// The open requests of an `Executing` stage that a crashed filing left. A
/// filing holds the stage dispute lock across its request write and the stage
/// write that names the request, so under that lock a request the stage does
/// not name is no filing in flight. The daemon settles such a request only
/// under adjudication. Empty when the lock stays held for `handshake`: a
/// filing in flight then cannot be told from a crash.
fn crashed_filings(request: &WaitRequest<'_>, handshake: Duration) -> Result<Vec<u32>> {
    let unnamed = |stage: &Stage| -> Vec<u32> {
        if stage.status != StageStatus::Executing {
            return Vec::new();
        }
        let receipts = &stage.tally.request_receipts;
        open_dispute_ids(request, &[])
            .into_iter()
            .filter(|id| !receipts.values().any(|named| named == id))
            .collect()
    };
    if unnamed(&load(request)?).is_empty() {
        return Ok(Vec::new());
    }
    let Ok(Some(_lock)) = dispute_lock(request, handshake) else {
        return Ok(Vec::new());
    };
    Ok(unnamed(&load(request)?))
}

/// The stage dispute lock within `handshake`; `None` when no filing ever
/// created its file, so nothing can hold it.
fn dispute_lock(request: &WaitRequest<'_>, handshake: Duration) -> Result<Option<OwnedFd>> {
    let stage_dir = request.work_dir.join("disputes").join(request.stage_id);
    if std::fs::symlink_metadata(stage_dir.join(".lock")).is_err() {
        return Ok(None);
    }
    lock_stage_dispute_dir_for_session(&stage_dir, handshake).map(Some)
}

fn observe(request: &WaitRequest<'_>, crashed: &[u32]) -> Result<Observation> {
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
            if unapplied == 0 && open_dispute_ids(request, crashed).is_empty() =>
        {
            Observation::Resumed(Box::new(stage))
        }
        StageStatus::NeedsAdjudication if unapplied == 0 => Observation::Retired(
            "every dispute has a verdict and the daemon completes the stage without this session"
                .to_string(),
        ),
        StageStatus::Executing | StageStatus::NeedsAdjudication => Observation::Waiting,
        status => Observation::Retired(format!("the stage is {status}")),
    })
}

/// The final outcome when the wait is over, with the round file removed;
/// `None` while a verdict is still outstanding.
fn settled(
    request: &WaitRequest<'_>,
    round: &mut Round,
    crashed: &[u32],
) -> Result<Option<WaitOutcome>> {
    let outcome = match observe(request, crashed)? {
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
            if round.add(open_dispute_ids(request, crashed)) {
                round.save()?;
            }
            return Ok(None);
        }
    };
    round.remove()?;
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
) -> Result<WaitOutcome> {
    let lock = dispute_lock(request, handshake).inspect_err(|error| {
        tracing::warn!("verdict wait ends without the dispute lock: {error:#}")
    });
    if let Some(outcome) = settled(request, round, crashed)? {
        return Ok(outcome);
    }
    drop(lease);
    let (stage_id, secs) = (request.stage_id, request.timeout.as_secs());
    if lock.is_err() {
        return Ok(WaitOutcome::Busy(report::busy(stage_id, secs)));
    }
    let ids = round.ids();
    let text = report::pending(request.work_dir, stage_id, &ids, secs);
    Ok(WaitOutcome::Pending(text))
}
