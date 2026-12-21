//! Applying verdict files written by adjudication sessions to stage state.

use anyhow::Result;
use std::cell::RefCell;
use std::collections::HashSet;
use std::os::fd::OwnedFd;
use std::path::Path;

use crate::fs::dispute_lock::lock_stage_dispute_dir_for_daemon;
use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};

use super::{clear_status_line, Orchestrator};

thread_local! {
    /// Stages whose verdict cannot be claimed and whose operator was told. Only
    /// the scheduling thread applies verdicts.
    static UNCLAIMABLE_VERDICTS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Tell the operator once that a stage's verdict cannot be claimed: a failure
/// that lasts would otherwise repeat on every tick. Returns whether this call
/// told them.
fn report_unclaimable_verdict(stage_id: &str, dispute_id: u32, error: &anyhow::Error) -> bool {
    let first = UNCLAIMABLE_VERDICTS.with(|set| set.borrow_mut().insert(stage_id.to_string()));
    if first {
        tracing::warn!(target: "loom::adjudication", stage = %stage_id, dispute = dispute_id,
            error = %format!("{error:#}"), "could not claim a verdict; retrying each tick");
        clear_status_line();
        eprintln!(
            "Stage '{stage_id}': the verdict on dispute {dispute_id} is waiting and the stage \
             keeps waiting with it: {error:#}"
        );
    }
    first
}

#[cfg(test)]
thread_local! {
    static AFTER_PENDING_SCAN: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        std::cell::RefCell::new(None);
}

#[cfg(test)]
fn after_pending_scan_once(hook: impl FnOnce() + 'static) {
    AFTER_PENDING_SCAN.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
}

#[cfg(test)]
fn run_after_pending_scan_hook() {
    AFTER_PENDING_SCAN.with(|slot| {
        if let Some(hook) = slot.borrow_mut().take() {
            hook();
        }
    });
}

#[cfg(test)]
#[path = "verdict_apply_tests.rs"]
mod verdict_apply_tests;

#[path = "verdict_resume.rs"]
mod resume;

#[cfg(test)]
#[path = "verdict_resume_tests.rs"]
mod resume_tests;

impl Orchestrator {
    /// Apply verdict files written by adjudication sessions to the
    /// stage state. See [`AdjudicatorRegistry::apply_pending_verdicts`].
    ///
    /// Retires every non-adjudication agent on the stage BEFORE the verdict
    /// applies: the agent that filed the dispute has never read the amended
    /// criteria, and left alive it would be adopted by the executor instead
    /// of a successor being spawned. A retirement that leaves survivors, or
    /// that fails outright, defers the verdict rather than re-queueing the
    /// stage onto a live writer.
    ///
    /// The exception is a stage session blocked in `loom stage verdict
    /// --wait`, the stage's only agent, alive and holding the verdict-wait
    /// lease: it is kept, unless the operator holds the stage. A verdict that
    /// re-queues the stage resumes it in place (`Executing`, same session,
    /// signal rewritten). When the verdict holds for completion, the stage
    /// keeps naming the waiting session. An escalation or an operator hold
    /// written meanwhile retires the session under the same claim.
    ///
    /// Ends by starting the completion of every stage a verdict left held
    /// (`start_verdict_completions`), once every verdict's claim has dropped.
    pub(crate) fn apply_pending_verdicts(&mut self) -> Result<()> {
        let work_dir = self.config.work_dir.clone();
        let pending = match self.adjudicators.pending_verdicts(&work_dir) {
            Ok(pending) => pending,
            Err(error) => {
                tracing::warn!(target: "loom::adjudication", %error,
                    "could not scan for pending verdicts; retrying next tick");
                return Ok(());
            }
        };
        #[cfg(test)]
        run_after_pending_scan_hook();
        for (stage_id, dispute_id) in pending {
            self.apply_one_verdict(&work_dir, &stage_id, dispute_id);
        }
        self.start_verdict_completions();
        Ok(())
    }

    /// One stage's lock or verdict failing is reported and left for the next
    /// tick: it must not stop any other stage, or the daemon.
    ///
    /// A session that waits for this verdict (`waiting_session_to_keep`)
    /// resumes on a re-queue and stays named on a completion hold.
    /// `settle_kept_session` handles escalation and operator holds under
    /// the same claim.
    fn apply_one_verdict(&mut self, work_dir: &Path, stage_id: &str, dispute_id: u32) {
        let Some((claim, retire)) = self.claim_verdict(work_dir, stage_id, dispute_id) else {
            return;
        };
        let keep = if retire {
            self.waiting_session_to_keep(stage_id)
        } else {
            None
        };
        // Keep the claim across retirement and application. Reset cannot
        // close an old verdict and expose a fresh session between them.
        if retire && keep.is_none() && !self.retire_agents_for_verdict(stage_id, dispute_id) {
            return;
        }
        // Read who wrote the verdict before applying it — the record is
        // read either way, so there is no reason to delay this past the
        // point where a failed apply would otherwise lose it.
        let judge = self
            .adjudicators
            .verdict_session_id(work_dir, stage_id, dispute_id);
        let kept_id = keep.as_ref().map(|session| session.id.as_str());
        let applied = self
            .adjudicators
            .apply_verdict_claimed(work_dir, stage_id, dispute_id, &claim, kept_id);
        let resumed = keep.and_then(|kept| self.settle_kept_session(stage_id, dispute_id, &kept));
        drop(claim);
        match applied {
            Ok(()) => self.retire_adjudicator(stage_id, dispute_id, judge.as_deref()),
            Err(error) => {
                tracing::warn!(
                    target: "loom::adjudication",
                    stage = %stage_id,
                    dispute = dispute_id,
                    %error,
                    "failed to apply verdict",
                );
            }
        }
        if let Some(session) = resumed {
            self.refresh_resumed_session(stage_id, &session);
        }
    }

    /// Take the stage's dispute claim and ask whether this verdict still
    /// needs its writer retired. `None`, reported once, when either fails.
    fn claim_verdict(
        &self,
        work_dir: &Path,
        stage_id: &str,
        dispute_id: u32,
    ) -> Option<(OwnedFd, bool)> {
        let stage_disputes = work_dir.join("disputes").join(stage_id);
        let claim = match lock_stage_dispute_dir_for_daemon(&stage_disputes) {
            Ok(claim) => claim,
            Err(error) => {
                report_unclaimable_verdict(stage_id, dispute_id, &error);
                return None;
            }
        };
        let retire = match self
            .adjudicators
            .verdict_needs_retirement(work_dir, stage_id, dispute_id, &claim)
        {
            Ok(retire) => retire,
            Err(error) => {
                report_unclaimable_verdict(stage_id, dispute_id, &error);
                return None;
            }
        };
        UNCLAIMABLE_VERDICTS.with(|set| set.borrow_mut().remove(stage_id));
        Some((claim, retire))
    }

    fn retire_agents_for_verdict(&mut self, stage_id: &str, dispute_id: u32) -> bool {
        match self.retire_disputing_agents(stage_id) {
            Ok(survivors) if survivors.is_empty() => true,
            Ok(survivors) => {
                clear_status_line();
                eprintln!(
                    "Deferring the verdict for stage '{stage_id}' dispute {dispute_id}: \
                     session(s) {} survived the retirement kill; take them down with \
                     'loom stage reset {stage_id} --kill-session'",
                    survivors.join(", ")
                );
                false
            }
            Err(error) => {
                clear_status_line();
                eprintln!(
                    "Deferring the verdict for stage '{stage_id}' dispute {dispute_id}: \
                     could not retire its agents: {error:#}"
                );
                false
            }
        }
    }

    /// Close the judge whose verdict was just applied. A judge's exit is
    /// ordinary, but a Claude Code session does not exit when its turn ends,
    /// and an idle judge blocks the next dispute on the stage:
    /// `claim_session_slot` refuses a second live adjudication session.
    fn retire_adjudicator(&mut self, stage_id: &str, dispute_id: u32, judge: Option<&str>) {
        let work_dir = self.config.work_dir.clone();
        for session in self.sessions_to_retire(&work_dir, stage_id, dispute_id, judge) {
            // Shared with the stalled-judge watchdog: both paths have to leave
            // identical state behind, or a stage stays blocked on a judge that
            // only looks live. See `super::judge_close`.
            self.close_adjudication_session(
                &session,
                SessionStatus::Completed,
                SessionExitReason::Completed,
            );
            clear_status_line();
            eprintln!(
                "Closed adjudication session '{}' for stage '{stage_id}' dispute {dispute_id}",
                session.id
            );
        }
    }

    /// Which session(s) to close for a just-applied verdict.
    ///
    /// With a recorded id, only that exact session is a candidate — and only
    /// once it is confirmed to be this stage's adjudicator, so a verdict
    /// naming the wrong session can never take another one down.
    fn sessions_to_retire(
        &self,
        work_dir: &Path,
        stage_id: &str,
        dispute_id: u32,
        judge: Option<&str>,
    ) -> Vec<Session> {
        let Some(id) = judge else {
            return self.idle_judges_if_no_dispute_remains(work_dir, stage_id, dispute_id);
        };
        match crate::fs::session_files::load_session_exact(work_dir, id) {
            Ok(Some(session))
                if session.session_type == SessionType::Adjudication
                    && session.stage_id.as_deref() == Some(stage_id) =>
            {
                vec![session]
            }
            Ok(_) => {
                tracing::warn!(
                    target: "loom::adjudication",
                    stage = %stage_id,
                    dispute = dispute_id,
                    session = %id,
                    "verdict names a session that is not this stage's live adjudicator; \
                     not closing it",
                );
                Vec::new()
            }
            Err(error) => {
                tracing::warn!(
                    target: "loom::adjudication",
                    stage = %stage_id,
                    dispute = dispute_id,
                    session = %id,
                    %error,
                    "failed to load the recorded adjudication session; not closing it",
                );
                Vec::new()
            }
        }
    }

    /// Fallback for a verdict recorded before `session_id` existed: close any
    /// live adjudication session for the stage, but only once no dispute is
    /// left unanswered — a live judge may still be working one of those.
    fn idle_judges_if_no_dispute_remains(
        &self,
        work_dir: &Path,
        stage_id: &str,
        dispute_id: u32,
    ) -> Vec<Session> {
        match self.adjudicators.unanswered_disputes(work_dir, stage_id) {
            Ok(0) => crate::orchestrator::session_registry::live_sessions_for_stage_of_type(
                work_dir,
                stage_id,
                SessionType::Adjudication,
            )
            .unwrap_or_default(),
            Ok(_) => Vec::new(),
            Err(error) => {
                tracing::warn!(
                    target: "loom::adjudication",
                    stage = %stage_id,
                    dispute = dispute_id,
                    %error,
                    "failed to check remaining disputes; leaving any live judge alone",
                );
                Vec::new()
            }
        }
    }
}
