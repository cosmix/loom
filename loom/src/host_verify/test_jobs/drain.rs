//! The daemon's read of `<worktree>/.loom-test/`: each tick it claims the
//! test requests of every live stage and queues a job for each.
//!
//! Any process of the stage's worktree writes that directory, so everything
//! in it is hostile: links, FIFOs, floods, old requests, names of the
//! project. Every access goes through one handle opened without following a
//! link. A request is attributed to the worktree its directory is in; nothing
//! in the file names a stage or a session.
//!
//! The order of the writes of one request is claim, job, note, and the
//! removal of the request's name last. A daemon that stops between two of
//! them finds the same job id again and starts no second job.

use std::collections::{BTreeSet, HashMap};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use anyhow::{anyhow, Result};

use super::{cancel_live, dir};
use crate::fs::session_files::load_session_exact;
use crate::fs::stage_store::load_stage;
use crate::git::worktree::{stage_worktree_path, tracks_test_request_dir};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{Stage, StageType};
use crate::native_worker::index::{stage_disposition, NativeDisposition};

pub(super) mod listing;
mod request;

use listing::{live_request_ids, prune_aged, scan_capped, Entry};
use request::Requests;

const NO_SESSION: &str = "the stage has no live session";
const TRACKED: &str = "the project tracks .loom-test/; loom test cannot use it";

type SessionAlive<'a> = &'a dyn Fn(&Session) -> Result<bool>;

/// What one pass over the request directories did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct DrainReport {
    /// Requests with a queued job.
    pub(crate) claimed: usize,
    pub(crate) refused: usize,
    /// Published and CLI names removed for their age.
    pub(crate) removed: usize,
}

/// Read the request directory of every live stage in `stage_ids` once.
/// `session_alive` answers `Err` when it cannot tell. No failure of one
/// request or one stage reaches another, or the caller.
pub(crate) fn drain_request_dirs(
    work_dir: &Path,
    repo_root: &Path,
    stage_ids: &[String],
    session_alive: SessionAlive<'_>,
) -> DrainReport {
    let mut live = Vec::new();
    for stage_id in stage_ids {
        match admit(work_dir, stage_id, session_alive) {
            Admission::Live(stage) => match stage_worktree_path(&stage, repo_root) {
                Ok(worktree) => live.push((stage, worktree)),
                Err(error) => refuse_once(work_dir, stage_id, "worktree", &format!("{error:#}")),
            },
            Admission::Dead => {
                if let Err(error) = cancel_live(work_dir, stage_id, NO_SESSION) {
                    warn_once(work_dir, stage_id, "cancel", &error);
                }
            }
            Admission::Unknown(error) => warn_once(work_dir, stage_id, "admission", &error),
        }
    }
    let mut users: HashMap<PathBuf, usize> = HashMap::new();
    for (_, worktree) in &live {
        *users.entry(worktree.clone()).or_default() += 1;
    }
    let mut report = DrainReport::default();
    for (stage, worktree) in &live {
        if users[worktree] > 1 {
            let reason = "two live stages share this worktree; loom test cannot tell them apart";
            refuse_once(work_dir, &stage.id, "shared", reason);
            continue;
        }
        if let Err(error) = drain_stage(work_dir, repo_root, stage, worktree, &mut report) {
            refuse_once(work_dir, &stage.id, "directory", &format!("{error:#}"));
        }
    }
    report
}

enum Admission {
    Live(Box<Stage>),
    /// Definitely nobody is left to read an answer.
    Dead,
    /// A probe failed: read nothing and cancel nothing this tick.
    Unknown(anyhow::Error),
}

fn admit(work_dir: &Path, stage_id: &str, session_alive: SessionAlive<'_>) -> Admission {
    let stage = match load_stage(stage_id, work_dir) {
        Ok(stage) => stage,
        Err(error) => return Admission::Unknown(error),
    };
    if stage.stage_type == StageType::Knowledge {
        return Admission::Dead;
    }
    let session = session_is_live(work_dir, &stage, session_alive);
    if matches!(session, Ok(true)) {
        return Admission::Live(Box::new(stage));
    }
    match (stage_disposition(work_dir, stage_id), session) {
        (NativeDisposition::Active(_), _) => Admission::Live(Box::new(stage)),
        (NativeDisposition::None, Ok(_)) => Admission::Dead,
        (NativeDisposition::Unverified(cause), _) => Admission::Unknown(anyhow!(cause)),
        (NativeDisposition::None, Err(error)) => Admission::Unknown(error),
    }
}

fn session_is_live(
    work_dir: &Path,
    stage: &Stage,
    session_alive: SessionAlive<'_>,
) -> Result<bool> {
    let mut failure = None;
    for session_id in [
        stage.session.as_deref(),
        stage.unit_record.contract_session.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        match single_session_is_live(work_dir, session_id, session_alive) {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    failure.map_or(Ok(false), Err)
}

fn single_session_is_live(
    work_dir: &Path,
    session_id: &str,
    session_alive: SessionAlive<'_>,
) -> Result<bool> {
    match load_session_exact(work_dir, session_id)? {
        Some(session) if session.status == SessionStatus::Running => session_alive(&session),
        _ => Ok(false),
    }
}

fn drain_stage(
    work_dir: &Path,
    repo_root: &Path,
    stage: &Stage,
    worktree: &Path,
    report: &mut DrainReport,
) -> Result<()> {
    let Some(dir) = dir::open_request_dir(repo_root, worktree)? else {
        return Ok(());
    };
    let now = SystemTime::now();
    let mut entries = list_names(work_dir, &stage.id, &dir)?;
    let aged = entries.iter().any(|entry| entry.aged(now));
    if !aged && entries.iter().all(|entry| entry.request_id().is_none()) {
        return Ok(());
    }
    if project_tracks_names(work_dir, repo_root, &stage.id, worktree) {
        return Ok(());
    }
    if aged {
        report.removed += prune_names(work_dir, &stage.id, &dir, &mut entries, now);
    }
    let requests = Requests {
        work_dir,
        stage,
        dir,
        now,
    };
    requests.take_all(entries, report)
}

fn list_names(work_dir: &Path, stage_id: &str, dir: &OwnedFd) -> Result<Vec<Entry>> {
    let listing = scan_capped(dir)?;
    if let Some(cap) = listing.capped {
        let reason = format!("more than {cap} names in the request directory");
        refuse_once(work_dir, stage_id, "names", &reason);
    }
    Ok(listing.entries)
}

/// Whether the project tracks the request directory, which refuses its stages. A question git
/// cannot answer refuses them too.
fn project_tracks_names(
    work_dir: &Path,
    repo_root: &Path,
    stage_id: &str,
    worktree: &Path,
) -> bool {
    let answer = tracks_test_request_dir(repo_root, worktree);
    if matches!(answer, Ok(false)) {
        return false;
    }
    if let Err(error) = answer {
        warn_once(work_dir, stage_id, "tracked", &error);
    }
    refuse_once(work_dir, stage_id, "tracked", TRACKED);
    true
}

/// Remove the aged names of `entries`; returns how many went.
fn prune_names(
    work_dir: &Path,
    stage_id: &str,
    dir: &OwnedFd,
    entries: &mut Vec<Entry>,
    now: SystemTime,
) -> usize {
    match live_request_ids(work_dir, stage_id) {
        Ok(live) => {
            let before = entries.len();
            prune_aged(dir, entries, &live, now);
            before - entries.len()
        }
        Err(error) => {
            warn_once(work_dir, stage_id, "prune", &error);
            0
        }
    }
}

/// Whether `what` of a stage is reported for the first time in this process.
/// The drain runs every tick, and a condition it reports usually stays.
fn first_report(work_dir: &Path, stage_id: &str, what: &'static str) -> bool {
    static REPORTED: Mutex<BTreeSet<(PathBuf, String, &'static str)>> = Mutex::new(BTreeSet::new());
    let mut reported = REPORTED.lock().unwrap_or_else(PoisonError::into_inner);
    reported.insert((work_dir.to_path_buf(), stage_id.to_string(), what))
}

fn refuse_once(work_dir: &Path, stage_id: &str, what: &'static str, reason: &str) {
    if first_report(work_dir, stage_id, what) {
        tracing::warn!(stage = %stage_id, %reason, "Test requests of the stage are not read");
        dir::record_refusal(work_dir, stage_id, None, reason);
    }
}

fn warn_once(work_dir: &Path, stage_id: &str, what: &'static str, error: &anyhow::Error) {
    if first_report(work_dir, stage_id, what) {
        let error = format!("{error:#}");
        tracing::warn!(stage = %stage_id, step = what, %error, "The test request drain failed");
    }
}

#[cfg(test)]
#[path = "drain_tests.rs"]
mod tests;
