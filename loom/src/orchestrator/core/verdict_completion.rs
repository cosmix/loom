//! The sweep that ends every verdict pass: a stage the verdict left held
//! (`NeedsAdjudication`, no session, every dispute applied) is completed from
//! its latest `loom stage complete` run when that run passed on its committed
//! tree, else gets the daemon's completion run there, or goes back to a fresh
//! session when the completion gates refuse it or no run can decide it.
//!
//! It reads the stage files, never `self.graph`: the graph's statuses were
//! synced earlier in the tick, before this pass applied the verdicts.
//!
//! Before that, a stage in `NeedsAdjudication` with every dispute applied,
//! its newest published one by a verdict, that still names a session (a crash
//! between a held verdict's transaction and the retirement of the session that
//! waited for it, or a retirement that left survivors) has its agents retired
//! under the dispute lock, which is taken and dropped inside that step.
//!
//! Lock order, per stage: the admission lock, then the dispute lock and the
//! stage file (a hand-back or a completion from the stored run) or the
//! host-job store (a submission), the order `loom stage reset` takes them in.
//! `flock` descriptors in one process conflict, so the sweep runs only where
//! none of these is held: after the verdict pass has dropped every dispute
//! claim, from a caller holding no lock (`initialize_run`, `run_tick`). The
//! retirement step's dispute lock is dropped before `start_verdict_completion`
//! takes the admission lock.

use std::os::fd::OwnedFd;
use std::path::Path;

use anyhow::Result;
use chrono::Utc;

use crate::fs::dispute_lock::lock_stage_dispute_dir_for_daemon;
use crate::fs::stage_admission;
use crate::fs::stage_store::{list_all_stages, load_stage};
use crate::host_verify::verdict_complete::{submit_verdict_completion, VerdictStart};
use crate::models::dispute::applied_marker;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::{
    dispute_ids, hand_back_held_stage, is_verdict_held, unapplied_dispute_count,
};
use crate::stage_service::dispute_is_orphaned;
use crate::verify::contracts::refusal::run_output_line;

use super::{clear_status_line, Orchestrator};

impl Orchestrator {
    /// Start the completion run of every verdict-held stage, and hand back
    /// each one the operator holds (`loom stage hold`) once no job decides
    /// it: the daemon never completes those.
    pub(super) fn start_verdict_completions(&mut self) {
        let work_dir = self.config.work_dir.clone();
        let stages = match list_all_stages(&work_dir) {
            Ok(stages) => stages,
            Err(error) => {
                tracing::warn!(target: "loom::adjudication", error = %format!("{error:#}"),
                    "could not list stages for verdict completions; retrying next tick");
                return;
            }
        };
        for stage in stages {
            let stage = if is_settled_with_session(&work_dir, &stage) {
                self.retire_left_session(&work_dir, &stage.id);
                match load_stage(&stage.id, &work_dir) {
                    Ok(reloaded) => reloaded,
                    Err(_) => continue,
                }
            } else {
                stage
            };
            // Checked again under the lock; a stage with an open dispute, a
            // session or another status takes no lock at all.
            if is_verdict_held(&work_dir, &stage) {
                start_verdict_completion(&work_dir, &stage.id);
            }
        }
    }

    /// Retire the session left on a settled stage, re-checked under the
    /// stage's dispute lock, which drops before this returns.
    fn retire_left_session(&mut self, work_dir: &Path, stage_id: &str) {
        let disputes = work_dir.join("disputes").join(stage_id);
        let Ok(_claim) = lock_stage_dispute_dir_for_daemon(&disputes) else {
            return;
        };
        match load_stage(stage_id, work_dir) {
            Ok(stage) if is_settled_with_session(work_dir, &stage) => {}
            _ => return,
        }
        let survivors = match self.retire_disputing_agents(stage_id) {
            Ok(survivors) => survivors,
            Err(error) => {
                tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                    error = %format!("{error:#}"),
                    "could not retire the session left on a settled stage; retrying next tick");
                return;
            }
        };
        if !survivors.is_empty() {
            tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                survivors = %survivors.join(", "),
                "sessions survived retirement on a settled stage; retrying next tick");
        }
    }
}

/// `NeedsAdjudication` with every dispute applied, the newest published one by
/// a verdict (not closed unjudged by a reset), still naming a session. A newer
/// request no filing published is never judged, so it does not count.
fn is_settled_with_session(work_dir: &Path, stage: &Stage) -> bool {
    let disputes = work_dir.join("disputes");
    stage.status == StageStatus::NeedsAdjudication
        && stage.session.is_some()
        && unapplied_dispute_count(work_dir, stage) == 0
        && dispute_ids(&disputes.join(&stage.id))
            .into_iter()
            .filter(|id| !dispute_is_orphaned(stage, *id))
            .max()
            .is_some_and(|newest| applied_marker(&disputes, &stage.id, newest).exists())
}

/// Submit the held stage's completion run or complete it from the run that
/// passed, else hand the stage back. An error hands it back too, with the
/// error as its one failure, so a lasting error never strands the stage.
fn start_verdict_completion(work_dir: &Path, stage_id: &str) {
    let (_admission, stage) = match admitted_stage(work_dir, stage_id) {
        Ok(admitted) => admitted,
        Err(error) => {
            tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                error = %format!("{error:#}"),
                "could not admit the verdict-held stage to its completion; retrying next tick");
            return;
        }
    };
    let started = submit_verdict_completion(work_dir, &stage, Utc::now());
    let Some((reason, failures)) = hand_back_cause(stage_id, started) else {
        return;
    };
    let release = if stage.held {
        " once it is released"
    } else {
        ""
    };
    let message = format!("{reason}; a fresh session starts with the verdict{release}");
    hand_back(work_dir, stage_id, &failures, &message);
}

/// Why the stage goes back to a fresh session and the failures its feedback
/// lists, or `None` once the submission settled it (a job decides it, or it
/// completed) or it is no longer held.
fn hand_back_cause(stage_id: &str, started: Result<VerdictStart>) -> Option<(String, Vec<String>)> {
    match started {
        Ok(VerdictStart::NotHeld) => None,
        Ok(VerdictStart::Waiting(job)) => {
            tracing::debug!(target: "loom::adjudication", stage = %stage_id, job = %job,
                "the verdict completion job still decides the stage");
            None
        }
        Ok(VerdictStart::Submitted(job)) => {
            clear_status_line();
            eprintln!(
                "Stage '{stage_id}': the verdict changed nothing in the plan; loom runs its \
                 completion on the committed tree (host job {job})"
            );
            None
        }
        Ok(VerdictStart::Reused { job, commit }) => {
            clear_status_line();
            eprintln!(
                "Stage '{stage_id}': the verdict changed nothing in the plan; loom completed it \
                 at {commit} from host job {job}, which passed on the same tree and checks"
            );
            None
        }
        Ok(VerdictStart::GatesRefused(refusal)) => {
            let first = refusal.lines().next().unwrap_or_default().to_string();
            Some((first, vec![refusal]))
        }
        Ok(VerdictStart::Ineligible(reason)) => Some((reason, Vec::new())),
        Err(error) => {
            let line = run_output_line(&format!("{error:#}"));
            Some((line.clone(), vec![line]))
        }
    }
}

/// The stage's admission lock and the stage reloaded under it. `loom stage
/// reset` holds that lock from reading the stage's job through cancelling it,
/// so a reset either ran first, and the reloaded stage is no longer held, or
/// runs after the submission and cancels the job queued here.
fn admitted_stage(work_dir: &Path, stage_id: &str) -> Result<(OwnedFd, Stage)> {
    let admission = stage_admission::lock_for_daemon(work_dir, stage_id)?;
    Ok((admission, load_stage(stage_id, work_dir)?))
}

/// Re-queue the held stage for a fresh session and tell the operator
/// `message`. A failure is logged; the next tick's sweep tries again.
fn hand_back(work_dir: &Path, stage_id: &str, failures: &[String], message: &str) {
    match hand_back_held_stage(work_dir, stage_id, failures) {
        Ok(true) => {
            clear_status_line();
            eprintln!("Stage '{stage_id}': {message}");
        }
        Ok(false) => {}
        Err(error) => tracing::warn!(target: "loom::adjudication", stage = %stage_id,
            error = %format!("{error:#}"),
            "could not hand the verdict-held stage to a fresh session; retrying next tick"),
    }
}

#[cfg(test)]
mod tests;
