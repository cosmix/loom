//! Daemon-driven stage gate submission (decision C1).
//!
//! When the last writing worker of a standard stage has returned and the
//! worktree differs from the last ended full check, or once an
//! integration-verify session has been quiet for the quiet period, the daemon
//! submits the stage's gate job itself: a full `Check` with no criterion
//! selection. What the job executes (first run vs. continued run) is decided
//! inside the job from the stage's results record, so the request keeps its
//! shape.
//!
//! Evidence of writing workers is read on every tick from the session's
//! subagent ledgers (`starts.jsonl` and `lifecycle.jsonl`) and the
//! native-worker records, because the daemon receives no event when a
//! subagent returns (a Claude stop reaches only the lifecycle journal).
//!
//! Invariants:
//! - Never supersedes a live job: submits only through `submit_if_idle`.
//! - Never cancels a session-joined or non-autorun job: cancels only through
//!   `cancel_own_autorun`.
//! - Single-threaded tick must not block: reads the worktree only for
//!   `Evaluate` (once per quiet point), never on `Wait`.
//! - Waits while a test job of the stage is queued or running: its command can
//!   still write build output into the worktree and holds a check slot, so the
//!   digest of a check submitted now could be stale before the check starts. No
//!   marker is saved, and the daemon's own check that already runs goes on.
//! - Tree digest is relative to HEAD: compares HEAD, tree digest, and gate
//!   inputs together.
//! - A failed `Evaluate` (such as an unreadable worktree) saves no marker, so
//!   the next tick retries and logs at `warn`.
//! - The submitted job carries the stage session's id so a later `loom check`
//!   of that session on the same tree joins it (`submit_coverage::covers`),
//!   and an uncovered check of the same session waits behind it instead of
//!   cancelling it (`waits_behind`).

use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Utc};

use super::Orchestrator;
use crate::fs::stage_store::load_stage;
use crate::git::worktree::{stage_worktree_path, WorktreeGit};
use crate::host_verify::digest::{head_in, tree_digest_in};
use crate::host_verify::submit::quiet::{
    cancel_own_autorun, decide_autorun, live_job, load_autorun_marker, marker_holds,
    save_autorun_marker, settled_quiet, submit_if_idle, tree_writers, AutorunAction, AutorunKind,
    AutorunMarker, AutorunView, AUTORUN_REQUEST_PREFIX,
};
use crate::host_verify::submit::recorded::{gate_inputs, last_full_check};
use crate::host_verify::submit::SubmitRequest;
use crate::host_verify::{new_job_id, test_jobs, JobKind};
use crate::models::session::SessionType;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::verify::contracts::store::load_freeze;
use crate::verify::criteria::CachePolicy;

const CANCEL_REASON: &str =
    "a worker started after the daemon started this check; the tree is changing";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AutorunOutcome {
    /// Not a stage the daemon gates now, or nothing changed.
    Idle,
    /// The daemon's own check was cancelled: a writer started after it.
    Cancelled(String),
    /// The last ended full check ran on this HEAD, tree and gate inputs.
    AlreadyChecked,
    /// A full check was queued; the job id.
    Submitted(String),
    /// A job became live between the decision and the submission.
    Busy,
}

impl Orchestrator {
    /// Run the autorun gate decision for every active stage session. Errors
    /// are logged at `warn` and isolated per stage so one stage never stops
    /// another or the daemon tick.
    pub(super) fn autorun_gates(&self) {
        let now = Utc::now();
        for (stage_id, session) in &self.active_sessions {
            if session.session_type != SessionType::Stage {
                continue;
            }
            match autorun_stage(
                &self.config.work_dir,
                &self.config.repo_root,
                stage_id,
                &session.id,
                now,
            ) {
                Ok(AutorunOutcome::Submitted(job)) => {
                    tracing::info!(stage = %stage_id, job = %job, "autorun submitted gate check");
                }
                Ok(AutorunOutcome::Cancelled(job)) => {
                    tracing::info!(
                        stage = %stage_id,
                        job = %job,
                        "autorun cancelled own gate check",
                    );
                }
                Ok(
                    AutorunOutcome::Idle | AutorunOutcome::AlreadyChecked | AutorunOutcome::Busy,
                ) => {}
                Err(error) => {
                    tracing::warn!(
                        stage = %stage_id,
                        error = %format!("{error:#}"),
                        "autorun gate decision failed",
                    );
                }
            }
        }
    }
}

/// Decide and act on daemon-driven gate submission for one stage session.
pub(super) fn autorun_stage(
    work_dir: &Path,
    repo_root: &Path,
    stage_id: &str,
    session_id: &str,
    now: DateTime<Utc>,
) -> Result<AutorunOutcome> {
    let stage = load_stage(stage_id, work_dir)?;
    let Some(kind) = autorun_kind(&stage, work_dir, session_id)? else {
        return Ok(AutorunOutcome::Idle);
    };
    let writers = tree_writers(work_dir, stage_id, session_id);
    let settled = settled_quiet(work_dir, stage_id, session_id, &writers, now)?;
    let marker = match load_autorun_marker(work_dir, stage_id)? {
        Some(marker) if marker_holds(work_dir, stage_id, &marker)? => Some(marker),
        _ => None,
    };
    let live = live_job(work_dir, stage_id)?;
    let view = AutorunView {
        kind,
        session_id,
        writing: writers.writing(),
        started: writers.started,
        settled,
        quiet_key: &writers.quiet_key,
        marker: marker.as_ref(),
        live: live.as_ref(),
    };
    match decide_autorun(&view) {
        AutorunAction::Wait => Ok(AutorunOutcome::Idle),
        AutorunAction::CancelOwn => match cancel_own_autorun(work_dir, stage_id, CANCEL_REASON)? {
            Some(job) => Ok(AutorunOutcome::Cancelled(job.id)),
            None => Ok(AutorunOutcome::Idle),
        },
        AutorunAction::Evaluate if test_jobs::live(work_dir, stage_id)? => Ok(AutorunOutcome::Idle),
        AutorunAction::Evaluate => evaluate(
            &stage,
            work_dir,
            repo_root,
            session_id,
            &writers.quiet_key,
            now,
        ),
    }
}

fn autorun_kind(stage: &Stage, work_dir: &Path, session_id: &str) -> Result<Option<AutorunKind>> {
    if stage.status != StageStatus::Executing || stage.session.as_deref() != Some(session_id) {
        return Ok(None);
    }
    match stage.stage_type {
        StageType::Standard => {
            let in_contract_phase = stage.plan_version == 2
                && !stage.contracts.is_empty()
                && load_freeze(work_dir, &stage.id)?.is_none();
            Ok((!in_contract_phase).then_some(AutorunKind::Standard))
        }
        StageType::IntegrationVerify => Ok(Some(AutorunKind::IntegrationVerify)),
        _ => Ok(None),
    }
}

fn evaluate(
    stage: &Stage,
    work_dir: &Path,
    repo_root: &Path,
    session_id: &str,
    quiet_key: &str,
    now: DateTime<Utc>,
) -> Result<AutorunOutcome> {
    let worktree = stage_worktree_path(stage, repo_root)?;
    let git = WorktreeGit::pinned(repo_root, &worktree)?;
    let head = head_in(&git)?;
    let tree_digest = tree_digest_in(&git)?;
    let inputs = gate_inputs(stage, work_dir)?;
    if let Some(run) = last_full_check(work_dir, &stage.id)? {
        if run.record.head == head && run.record.tree_digest == tree_digest && run.inputs == inputs
        {
            let marker = AutorunMarker {
                session_id: session_id.to_string(),
                quiet_key: quiet_key.to_string(),
                job_id: None,
            };
            save_autorun_marker(work_dir, &stage.id, &marker)?;
            return Ok(AutorunOutcome::AlreadyChecked);
        }
    }
    let request_id = format!("{AUTORUN_REQUEST_PREFIX}{}", new_job_id());
    let request = SubmitRequest {
        stage_id: &stage.id,
        session_id,
        request_id: &request_id,
        kind: JobKind::Check,
        head: &head,
        tree_digest: &tree_digest,
        cache: CachePolicy::from_env(),
        criteria: None,
    };
    match submit_if_idle(work_dir, &request, now)? {
        Some(job) => {
            let marker = AutorunMarker {
                session_id: session_id.to_string(),
                quiet_key: quiet_key.to_string(),
                job_id: Some(job.id.clone()),
            };
            save_autorun_marker(work_dir, &stage.id, &marker)?;
            Ok(AutorunOutcome::Submitted(job.id))
        }
        None => Ok(AutorunOutcome::Busy),
    }
}

#[cfg(test)]
#[path = "gate_autorun_tests.rs"]
mod tests;
