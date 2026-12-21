//! The sweep that ends every verdict pass: a stage the verdict left held
//! is completed from its latest `loom stage complete` run when that run
//! passed on its committed tree, or gets the daemon's completion run there.
//! If the completion cannot start, the waiting session resumes with the cause
//! in its feedback. A sessionless stage goes back to the queue.
//!
//! It reads the stage files, never `self.graph`: the graph's statuses were
//! synced earlier in the tick, before this pass applied the verdicts.
//!
//! A named session stays while it waits on the verdict completion. The sweep
//! retires it under the dispute lock if it stops waiting, dies, or the operator
//! holds the stage; a completion run already queued or running goes on. An
//! unconfirmed retirement is retried on the next sweep.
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
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::adjudication::{hand_back_held_stage, is_verdict_held};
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
            if !is_verdict_held(&work_dir, &stage) {
                continue;
            }
            if stage.session.is_some()
                && !self.kept_session_waits(&stage, Utc::now())
                && !self.retire_left_session(&work_dir, &stage.id)
            {
                continue;
            }
            start_verdict_completion(&work_dir, &stage.id);
        }
    }

    /// Recheck the need to retire under the dispute lock. Defer completion
    /// and hand-back if retirement is needed and the session may still be alive.
    fn retire_left_session(&mut self, work_dir: &Path, stage_id: &str) -> bool {
        let disputes = work_dir.join("disputes").join(stage_id);
        let Ok(_claim) = lock_stage_dispute_dir_for_daemon(&disputes) else {
            return false;
        };
        let Ok(stage) = load_stage(stage_id, work_dir) else {
            return false;
        };
        if !is_verdict_held(work_dir, &stage)
            || stage.session.is_none()
            || self.kept_session_waits(&stage, Utc::now())
        {
            return true;
        }
        let survivors = match self.retire_left_waiter(stage_id) {
            Ok(survivors) => survivors,
            Err(error) => {
                tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                    error = %format!("{error:#}"),
                    "could not retire the session left on a settled stage; retrying next tick");
                return false;
            }
        };
        if !survivors.is_empty() {
            tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                survivors = %survivors.join(", "),
                "sessions survived retirement on a settled stage; retrying next tick");
        }
        survivors.is_empty()
    }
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
    hand_back(work_dir, stage_id, &failures, &reason);
}

/// Why the stage is handed back and the failures its feedback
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
        Ok(VerdictStart::Ineligible(reason)) => Some((reason.clone(), vec![reason])),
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

/// Hand the stage back and report which session will take it. A failed
/// hand-back is logged for the next sweep to retry.
fn hand_back(work_dir: &Path, stage_id: &str, failures: &[String], reason: &str) {
    match hand_back_held_stage(work_dir, stage_id, failures) {
        Ok(true) => {
            let message = match load_stage(stage_id, work_dir) {
                Ok(stage) if stage.status == StageStatus::Executing => {
                    "the session that waited resumes with the verdict"
                }
                Ok(stage) if stage.held => {
                    "a fresh session starts with the verdict once it is released"
                }
                Ok(_) => "a fresh session starts with the verdict",
                Err(error) => {
                    tracing::warn!(target: "loom::adjudication", stage = %stage_id, %error,
                        "could not reload the stage after handing back its verdict");
                    return;
                }
            };
            clear_status_line();
            eprintln!("Stage '{stage_id}': {reason}; {message}");
        }
        Ok(false) => {}
        Err(error) => tracing::warn!(target: "loom::adjudication", stage = %stage_id,
            error = %format!("{error:#}"),
            "could not hand back the verdict-held stage; retrying next tick"),
    }
}

#[cfg(test)]
pub(super) mod tests;
