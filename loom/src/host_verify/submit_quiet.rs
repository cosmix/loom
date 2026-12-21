//! What the daemon needs to decide a stage's own check: which of the session's
//! workers write the tree, how long the stage has been quiet, what it decided
//! last, and the submit/cancel steps that never disturb a job a session asked for.
//!
//! The writer predicate lives here, not in `commands`, because no module
//! outside `commands` may import that one (`layering_contracts`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{Submission, SubmitRequest};
use crate::host_verify::store_fs::{create_dirs, open_root, read_json, replace_file};
use crate::host_verify::{store, JobKind, JobRecord, JobState};
use crate::native_worker::index::{stage_disposition, stage_units};
use crate::provider_data::ledger::json_lines;
use crate::subagent_lifecycle::claude_running::{
    started_workers, stopped_since, worker_handed_back, StartedWorker,
};
use crate::subagent_lifecycle::LifecycleRecord;
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;

/// Agent types that read the tree and never write it.
pub(crate) const READ_ONLY_AGENT_TYPES: [&str; 4] = [
    REVIEWER_AGENT_TYPE,
    "loom-logic-prober",
    "Explore",
    "loom-advisor",
];
/// Every request id the daemon's own check carries starts with this.
pub(crate) const AUTORUN_REQUEST_PREFIX: &str = "autorun-";
const MARKER_FILE: &str = "autorun.json";
const QUIET_FILE: &str = "autorun-quiet.json";
const MARKER_MAX_BYTES: usize = 4096;

/// How long no writer may have been out, or started, before the daemon checks.
///
/// A gap between two waves of workers, and the main agent's own edits between
/// them, would otherwise start a full check that compiles beside the next wave
/// and can fail on a half-written tree. Revisit when a stage's waves routinely
/// start more than 90 seconds apart.
pub(crate) const QUIET_PERIOD_SECS: i64 = 90;

/// The session's subagents that write the stage's tree, and its native units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeWriters {
    /// `(agent type, agent id)` of each writing subagent still out.
    pub(crate) out: Vec<(String, String)>,
    /// Why a native unit is active or unverifiable, if one is.
    pub(crate) native: Option<String>,
    /// Whether any writer or native unit ever started.
    pub(crate) started: bool,
    /// Identifies the set of writer starts; any new start changes it.
    pub(crate) quiet_key: String,
}

impl TreeWriters {
    pub(crate) fn writing(&self) -> bool {
        !self.out.is_empty() || self.native.is_some()
    }
}

fn is_writer(agent_type: &str) -> bool {
    !READ_ONLY_AGENT_TYPES.contains(&agent_type)
}

pub(crate) fn tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters {
    let out = workers_out(work_dir, stage_id, session_id, worker_handed_back)
        .into_iter()
        .filter(|(agent_type, _)| is_writer(agent_type))
        .collect();
    let native = stage_disposition(work_dir, stage_id).blocker(stage_id);
    let starts: Vec<StartedWorker> = started_workers(work_dir, stage_id, session_id)
        .into_iter()
        .filter(|worker| is_writer(&worker.agent_type))
        .collect();
    let mut units: Vec<(String, String)> = stage_units(work_dir, stage_id)
        .into_iter()
        .filter_map(Result::ok)
        .map(|unit| (unit.manifest.unit_id, unit.manifest.invocation_id))
        .collect();
    units.sort();
    let mut text = String::new();
    for worker in &starts {
        let started = worker.started.to_rfc3339();
        let parent = &worker.parent_session_id;
        text.push_str(&format!(
            "claude\t{parent}\t{}\t{started}\n",
            worker.agent_id
        ));
    }
    for (unit, invocation) in &units {
        text.push_str(&format!("native\t{unit}\t{invocation}\n"));
    }
    TreeWriters {
        out,
        native,
        started: !starts.is_empty() || !units.is_empty(),
        quiet_key: crate::utils::sha256_hex(text.as_bytes()),
    }
}

/// `(agent type, agent id)` of each worker this session started that has no
/// recorded stop since its latest start and that `done` does not count as
/// returned, in start order.
pub(crate) fn workers_out(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    done: impl Fn(&StartedWorker) -> bool,
) -> Vec<(String, String)> {
    let dir = work_dir.join("subagents").join(stage_id);
    let records = lifecycle_records(&dir.join("lifecycle.jsonl"));
    let mut seen = HashSet::new();
    started_workers(work_dir, stage_id, session_id)
        .into_iter()
        .filter(|worker| !stopped_since(&records, stage_id, session_id, worker) && !done(worker))
        .filter(|worker| seen.insert(worker.agent_id.clone()))
        .map(|worker| (worker.agent_type, worker.agent_id))
        .collect()
}

/// The stage's lifecycle journal rows that parse, in file order.
fn lifecycle_records(journal: &Path) -> Vec<LifecycleRecord> {
    json_lines(journal)
        .into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutorunKind {
    Standard,
    IntegrationVerify,
}

/// What the daemon decided for a quiet point; `job_id` is the check it
/// submitted (`None` when the tree was already checked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AutorunMarker {
    pub(crate) session_id: String,
    pub(crate) quiet_key: String,
    pub(crate) job_id: Option<String>,
}

/// When the daemon first saw this session's writers quiet under this key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QuietSeen {
    pub(crate) session_id: String,
    pub(crate) quiet_key: String,
    pub(crate) since: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AutorunView<'a> {
    pub(crate) kind: AutorunKind,
    pub(crate) session_id: &'a str,
    pub(crate) writing: bool,
    pub(crate) started: bool,
    pub(crate) settled: bool,
    pub(crate) quiet_key: &'a str,
    pub(crate) marker: Option<&'a AutorunMarker>,
    pub(crate) live: Option<&'a JobRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AutorunAction {
    Wait,
    CancelOwn,
    Evaluate,
}

pub(crate) fn decide_autorun(view: &AutorunView<'_>) -> AutorunAction {
    if view.writing {
        return match view.live {
            Some(job) if is_own_autorun(job) => AutorunAction::CancelOwn,
            _ => AutorunAction::Wait,
        };
    }
    if view.live.is_some() {
        return AutorunAction::Wait;
    }
    let fresh = view.marker.is_none_or(|marker| {
        marker.session_id != view.session_id || marker.quiet_key != view.quiet_key
    });
    // A new integration-verify session is fresh before any worker runs: the
    // check comes one quiet period after the session starts.
    let ready = match view.kind {
        AutorunKind::Standard => view.started && view.settled,
        AutorunKind::IntegrationVerify => view.settled,
    };
    if ready && fresh {
        AutorunAction::Evaluate
    } else {
        AutorunAction::Wait
    }
}

/// A check whose every request is the daemon's own, whatever its state.
pub(crate) fn requested_only_by_autorun(job: &JobRecord) -> bool {
    job.kind == JobKind::Check
        && !job.requests.is_empty()
        && job
            .requests
            .iter()
            .all(|id| id.starts_with(AUTORUN_REQUEST_PREFIX))
}

/// The daemon's own check that has not ended.
pub(crate) fn is_own_autorun(job: &JobRecord) -> bool {
    requested_only_by_autorun(job) && !job.state.is_terminal()
}

/// Whether the stage's writers have been quiet for [`QUIET_PERIOD_SECS`].
///
/// The period is measured from the first tick that saw the stage quiet under
/// the current key, so no provider needs to report a stop time. The record is
/// written only when the key changes, never on every tick.
pub(crate) fn settled_quiet(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    writers: &TreeWriters,
    now: DateTime<Utc>,
) -> Result<bool> {
    if writers.writing() {
        return Ok(false);
    }
    let seen: Option<QuietSeen> =
        load_stage_json(work_dir, (stage_id, QUIET_FILE), MARKER_MAX_BYTES)?;
    match seen {
        Some(seen) if seen.session_id == session_id && seen.quiet_key == writers.quiet_key => {
            Ok(now - seen.since >= chrono::Duration::seconds(QUIET_PERIOD_SECS))
        }
        _ => {
            let fresh = QuietSeen {
                session_id: session_id.to_string(),
                quiet_key: writers.quiet_key.clone(),
                since: now,
            };
            save_stage_json(work_dir, stage_id, QUIET_FILE, &fresh)?;
            Ok(false)
        }
    }
}

/// Whether the marker's quiet point still counts as decided. It stops holding
/// when its job was interrupted (a daemon restart), cancelled before any
/// session joined it, or is gone from disk: the point may never have got its
/// check, so it is decided again.
pub(crate) fn marker_holds(
    work_dir: &Path,
    stage_id: &str,
    marker: &AutorunMarker,
) -> Result<bool> {
    let Some(job_id) = marker.job_id.as_deref() else {
        return Ok(true);
    };
    let current = store::load_current(work_dir, stage_id)?.filter(|job| job.id == job_id);
    let job = match current {
        Some(job) => Some(job),
        None => store::load_job_record(work_dir, stage_id, job_id)?,
    };
    // A job no longer on disk does not hold. `store::prune_jobs` keeps only the
    // newest job directories and prunes applied Cancelled and Interrupted jobs
    // like any other, so a missing record cannot be read as "decided": the job
    // may be exactly a check that never ran. Deciding again is safe for a job
    // that did run: `evaluate` compares HEAD, tree and gate inputs with the last
    // ended full check and, when they match, saves a marker without a job
    // instead of submitting a duplicate.
    Ok(match job {
        None => false,
        Some(job) => match job.state {
            JobState::Interrupted => false,
            JobState::Cancelled => !requested_only_by_autorun(&job),
            _ => true,
        },
    })
}

/// The stage's current job when it has not ended, else its waiting job when
/// that has not ended.
pub(crate) fn live_job(work_dir: &Path, stage_id: &str) -> Result<Option<JobRecord>> {
    let live = |job: &JobRecord| !job.state.is_terminal();
    if let Some(job) = store::load_current(work_dir, stage_id)?.filter(live) {
        return Ok(Some(job));
    }
    Ok(store::load_pending(work_dir, stage_id)?.filter(live))
}

/// Submit `request` only when the stage has no live job.
///
/// The idle check and the submission are two steps, not one lock: the daemon's
/// tick thread submits every Check (session requests reach `submit` through the
/// inbox drain on that same thread), so no Check becomes live between them. A
/// completion, freeze or verdict completion that does is never cancelled,
/// because `submit` refuses a Check behind such a job.
pub(crate) fn submit_if_idle(
    work_dir: &Path,
    request: &SubmitRequest<'_>,
    now: DateTime<Utc>,
) -> Result<Option<JobRecord>> {
    if live_job(work_dir, request.stage_id)?.is_some() {
        return Ok(None);
    }
    match super::submit(work_dir, request, now)? {
        Submission::Queued(job) | Submission::Joined(job) => Ok(Some(job)),
        Submission::Refused(reason) => {
            tracing::info!(stage = %request.stage_id, %reason, "the daemon's check was refused");
            Ok(None)
        }
        Submission::Waiting { .. } | Submission::Superseded { .. } => {
            bail!(
                "stage '{}': a job became live between the idle check and the submission",
                request.stage_id
            )
        }
    }
}

/// Cancel the stage's current job when it is the daemon's own check. The
/// waiting slot is never touched: a check a session queued behind the daemon's
/// job is the session's own.
pub(crate) fn cancel_own_autorun(
    work_dir: &Path,
    stage_id: &str,
    reason: &str,
) -> Result<Option<JobRecord>> {
    let _lock = store::lock_stage(work_dir, stage_id)?;
    let Some(mut record) = store::load_current(work_dir, stage_id)?.filter(is_own_autorun) else {
        return Ok(None);
    };
    super::end(&mut record, reason, Utc::now());
    store::save_current(work_dir, &record)?;
    Ok(Some(record))
}

pub(crate) fn load_autorun_marker(
    work_dir: &Path,
    stage_id: &str,
) -> Result<Option<AutorunMarker>> {
    load_stage_json(work_dir, (stage_id, MARKER_FILE), MARKER_MAX_BYTES)
}

pub(crate) fn save_autorun_marker(
    work_dir: &Path,
    stage_id: &str,
    marker: &AutorunMarker,
) -> Result<()> {
    save_stage_json(work_dir, stage_id, MARKER_FILE, marker)
}

fn stage_rel(stage_id: &str) -> Result<PathBuf> {
    crate::validation::validate_id(stage_id)?;
    Ok(Path::new(store::VERIFICATION_DIR).join(stage_id))
}

/// Read `verification/<stage>/<name>` (at most `max` bytes); absent is `None`.
pub(super) fn load_stage_json<T: DeserializeOwned>(
    work_dir: &Path,
    (stage_id, name): (&str, &str),
    max: usize,
) -> Result<Option<T>> {
    read_json(work_dir, &stage_rel(stage_id)?.join(name), max)
}

/// Write `verification/<stage>/<name>` through the no-follow store helpers.
pub(super) fn save_stage_json<T: Serialize>(
    work_dir: &Path,
    stage_id: &str,
    name: &str,
    value: &T,
) -> Result<()> {
    let dir = stage_rel(stage_id)?;
    let bytes =
        serde_json::to_vec_pretty(value).with_context(|| format!("cannot encode {name}"))?;
    let root = open_root(work_dir)?;
    create_dirs(&root, &dir)?;
    replace_file(&root, &dir.join(name), &bytes)
}

#[cfg(test)]
#[path = "submit_quiet_tests.rs"]
mod tests;
