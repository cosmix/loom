//! The daemon as the one observer of every stage's change fingerprint
//! (DESIGN D12, D13; `verify::review::observer` has the why).
//!
//! `Request::ObserveChanges` names a stage and nothing else. The worktree and
//! target branch come from the stage record and this state directory's own
//! repository root and configuration, never from the caller, who may be a
//! sandboxed agent; `client.rs` settles authentication and stage ownership
//! as for every other self-service request (`self_service.rs`). Git runs
//! pinned to the stage's registered git directory (`WorktreeGit::pinned`),
//! never to whatever the worktree's `.git` file names.
//!
//! A stage session's sandbox cannot reach this socket, so its `loom stage
//! complete` compares no fingerprint. The daemon runs both fingerprint gates
//! here instead (`check_completion_gates`, through `host_verify::gates`):
//! before it queues a completion run, and again when it applies one
//! (`host_verify::apply`).

use anyhow::{Context, Result};
use std::path::Path;

use super::core::DaemonServer;
use super::lock::{inspect_lock, LockState};
use crate::daemon::protocol::Response;
use crate::fs::stage_store::load_stage;
use crate::git::worktree::WorktreeGit;
use crate::models::stage::Stage;
use crate::verify::integrity;
use crate::verify::review::fingerprint::{self, ChangeFingerprint};
use crate::verify::review::gate;

impl DaemonServer {
    /// Whether this process holds positive evidence that no daemon owns the
    /// state directory `work_dir`: its singleton lock is a regular file that
    /// opens without following a symlink, and a non-blocking shared
    /// `flock` on it succeeds (held through the file metadata check). A missing
    /// lock file, one that cannot be opened or is not regular, a held lock,
    /// and a failed probe all answer `false`: inside a sandbox, which can hide the
    /// state directory or mount `/dev/null` over a name, none of them proves
    /// anything. Like `check_status`, the probe briefly contends with a
    /// `loom run` starting at the same instant.
    pub(crate) fn proven_stopped(work_dir: &Path) -> bool {
        match inspect_lock(work_dir) {
            LockState::Free(Some(lock)) => lock.metadata().is_ok_and(|meta| meta.is_file()),
            LockState::Free(None) | LockState::Held(_) | LockState::Indeterminate => false,
        }
    }
}

/// Serve one `ObserveChanges`: the stage's change fingerprint as this daemon
/// computes it, with the target branch it measured against. A stage that
/// cannot be fingerprinted comes back as a `Response::Error` naming why.
pub(super) fn handle_observe_changes(work_dir: &Path, stage_id: &str) -> Response {
    match observe(work_dir, stage_id) {
        Ok((target_branch, fingerprint)) => Response::ChangesObserved {
            target_branch,
            fingerprint,
        },
        Err(error) => Response::Error {
            message: format!("Change fingerprint unavailable: {error:#}"),
        },
    }
}

fn observe(work_dir: &Path, stage_id: &str) -> Result<(String, ChangeFingerprint)> {
    // The stage id arrives unvalidated from the wire and names files.
    crate::validation::validate_id(stage_id).context("invalid stage id")?;
    let stage = load_stage(stage_id, work_dir)?;
    let (repo, target_branch) = stage_worktree_and_target(work_dir, &stage)?;
    let fingerprint = fingerprint::compute_local(&repo, &target_branch)?;
    Ok((target_branch, fingerprint))
}

/// DESIGN D13 and D12 for a stage the gates cover (`gate::covers`), measured
/// by this daemon: fail unless `reviews/<stage>/integrity.json` accepts every
/// test-integrity event of the worktree, every changed file is covered by a
/// review round at its current content, one well-formed unscoped round is
/// recorded, and no finding is open. Any other stage passes. The daemon runs
/// this before it queues a completion run and again when it applies the run
/// (`host_verify::gates`).
pub(crate) fn check_completion_gates(work_dir: &Path, stage_id: &str) -> Result<()> {
    let stage = load_stage(stage_id, work_dir)?;
    if !gate::covers(&stage) {
        return Ok(());
    }
    let (repo, changes) =
        observed_changes(work_dir, &stage).context("the completion gates have nothing to check")?;
    integrity::check_changes(&stage, work_dir, &repo, &changes)?;
    gate::check(&stage, work_dir, &changes)
}

/// The test-integrity half of [`check_completion_gates`], measured the same
/// way. A full `loom check` runs it so an event surfaces while the stage can
/// still revert or dispute it, rather than first at `loom stage complete`.
/// The review half stays with completion: review rounds follow the checks.
/// `None` for a stage the gates do not cover.
pub(crate) fn check_integrity_gate(work_dir: &Path, stage: &Stage) -> Option<Result<()>> {
    gate::covers(stage).then(|| {
        let (repo, changes) = observed_changes(work_dir, stage)
            .context("the test-integrity gate has nothing to check")?;
        integrity::check_changes(stage, work_dir, &repo, &changes)
    })
}

/// The review half, for the full `loom check` of a merge resolver: the files
/// its merge leaves due need a round before `loom stage merge --resolved`,
/// which reruns every criterion. `None` for a stage the gates do not cover.
pub(crate) fn check_review_gate(work_dir: &Path, stage: &Stage) -> Option<Result<()>> {
    gate::covers(stage).then(|| {
        let (_, changes) =
            observed_changes(work_dir, stage).context("the review gate has nothing to check")?;
        gate::check(stage, work_dir, &changes)
    })
}

fn observed_changes(work_dir: &Path, stage: &Stage) -> Result<(WorktreeGit, ChangeFingerprint)> {
    let (repo, target_branch) = stage_worktree_and_target(work_dir, stage)?;
    let changes = fingerprint::compute_local(&repo, &target_branch)
        .context("failed to compute the worktree's change fingerprint")?;
    Ok((repo, changes))
}

/// The stage's test-integrity events as this daemon measures them: its
/// worktree scanned against the configured target branch, the base the
/// completion gates use.
pub(super) use crate::stage_service::observer::stage_worktree_and_target;

#[cfg(test)]
#[path = "observer_tests.rs"]
mod tests;
