//! Keeping the disputing session that waits for its verdict.
//!
//! A session blocked in `loom stage verdict --wait` holds the verdict-wait
//! lease in its scratch directory. At apply time, under the dispute claim,
//! the daemon keeps such a session instead of retiring it: a verdict that
//! re-queues the stage resumes it (`Stage::resume_from_verdict`), and a
//! verdict that holds for completion keeps it waiting. Escalation or an
//! operator hold retires it under the claim. See `apply_one_verdict`.

use chrono::{DateTime, TimeDelta, Utc};

use crate::fs::session_files::load_session_exact;
use crate::fs::verdict_wait_lease::{self, LeaseProbe};
use crate::git;
use crate::handoff::find_continuation_handoff_name;
use crate::models::constants::MAX_VERDICT_WAIT_SECS;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::models::worktree::Worktree;
use crate::orchestrator::adjudication::unapplied_dispute_count;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::monitor::heartbeat::refresh_for_resume;
use crate::orchestrator::monitor::{heartbeat_path, read_heartbeat};
use crate::orchestrator::signals::{generate_signal_with_skills, SignalInputs};
use crate::orchestrator::terminal::launch::session_scratch_dir;
use crate::orchestrator::tick::Phase;

use super::super::stage_executor::get_dependency_status;
use super::super::{clear_status_line, Orchestrator};

/// How long a kept session may go without holding the verdict-wait lease
/// before the sweep retires it: one full wait call plus a model turn.
const KEPT_WAIT_GRACE_SECS: i64 = MAX_VERDICT_WAIT_SECS as i64 + 120;

impl Orchestrator {
    /// The stage's only retirable agent when it is a `SessionType::Stage` session, `Running`,
    /// named by `stage.session`, confirmed alive by `self.backend.is_session_alive`, and its
    /// scratch lease probes `Held`. `None` in every other case, including any error and a
    /// stage the operator holds (`loom stage hold`).
    pub(super) fn waiting_session_to_keep(&self, stage_id: &str) -> Option<Session> {
        let stage = self.load_stage(stage_id).ok()?;
        if stage.held {
            return None;
        }
        let named = stage.session.as_deref()?;
        let mut agents = self.retirable_agents(stage_id, &stage).ok()?;
        if agents.len() != 1 {
            return None;
        }
        let session = agents.pop()?;
        if session.id != named || !self.is_running_stage_session(&session) {
            return None;
        }
        let scratch = session_scratch_dir(&self.config.work_dir, &session.id).ok()?;
        (verdict_wait_lease::probe(&scratch, stage_id, &session.id) == LeaseProbe::Held)
            .then_some(session)
    }

    fn is_running_stage_session(&self, session: &Session) -> bool {
        session.session_type == SessionType::Stage
            && session.status == SessionStatus::Running
            && matches!(self.backend.is_session_alive(session), Ok(true))
    }

    /// The named, live stage session still waits if its lease is held or it
    /// has a recent heartbeat, whatever else the lease probes as. An operator hold or any
    /// error makes the session eligible for retirement.
    pub(in crate::orchestrator::core) fn kept_session_waits(
        &self,
        stage: &Stage,
        now: DateTime<Utc>,
    ) -> bool {
        let Some(session_id) = stage.session.as_deref().filter(|_| !stage.held) else {
            return false;
        };
        let work_dir = &self.config.work_dir;
        let Ok(Some(session)) = load_session_exact(work_dir, session_id) else {
            return false;
        };
        if session.stage_id.as_deref() != Some(stage.id.as_str())
            || !self.is_running_stage_session(&session)
        {
            return false;
        }
        let Ok(scratch) = session_scratch_dir(work_dir, session_id) else {
            return false;
        };
        match verdict_wait_lease::probe(&scratch, &stage.id, session_id) {
            LeaseProbe::Held => true,
            // A wait that locked the lease and has not yet written its record
            // probes as foreign, so only the heartbeat can rule it out.
            LeaseProbe::Free | LeaseProbe::Foreign | LeaseProbe::Unreadable => {
                read_heartbeat(&heartbeat_path(work_dir, &stage.id)).is_ok_and(|heartbeat| {
                    heartbeat.session_id == session_id
                        && now.signed_duration_since(heartbeat.timestamp)
                            < TimeDelta::seconds(KEPT_WAIT_GRACE_SECS)
                })
            }
        }
    }

    /// Reload the stage under the dispute claim. Refresh the named session's
    /// heartbeat on resume or when the last verdict holds for completion.
    /// Return the session on resume so the caller can rewrite its signal.
    /// Retire the session on escalation or an operator hold.
    pub(super) fn settle_kept_session(
        &mut self,
        stage_id: &str,
        dispute_id: u32,
        kept: &Session,
    ) -> Option<Session> {
        let stage = match self.load_stage(stage_id) {
            Ok(stage) => stage,
            Err(error) => {
                tracing::warn!(target: "loom::adjudication", stage = %stage_id,
                    dispute = dispute_id, %error, "could not reload the stage of a kept session");
                return None;
            }
        };
        if stage.session.as_deref() != Some(kept.id.as_str()) {
            return None;
        }
        match stage.status {
            StageStatus::Executing => {
                self.refresh_resume_heartbeat(stage_id, &kept.id);
                return Some(kept.clone());
            }
            StageStatus::NeedsAdjudication if !stage.held => {
                if unapplied_dispute_count(&self.config.work_dir, &stage) == 0 {
                    self.refresh_resume_heartbeat(stage_id, &kept.id);
                }
                return None;
            }
            StageStatus::NeedsAdjudication
            | StageStatus::NeedsHumanReview
            | StageStatus::Queued => {}
            _ => return None,
        }
        let result = self.retire_stage_agents(stage_id, stage.status);
        report_kept_retirement(stage_id, dispute_id, result);
        None
    }

    /// The resumed session's heartbeat shows progress now, so the silence
    /// watchdog measures from the resume and the watcher clears a hung latch.
    fn refresh_resume_heartbeat(&self, stage_id: &str, session_id: &str) {
        if let Err(error) = refresh_for_resume(
            &self.config.work_dir,
            stage_id,
            session_id,
            "resumed after a verdict",
        ) {
            tracing::warn!(stage = %stage_id, session = %session_id, %error,
                "could not refresh the heartbeat of a session resumed after its verdict");
        }
    }

    /// After the claim drops: rewrite the resumed session's signal in place and bring the
    /// graph node to Executing. A failure is logged and changes no stage state.
    pub(super) fn refresh_resumed_session(&mut self, stage_id: &str, session: &Session) {
        let work_dir = self.config.work_dir.clone();
        let regenerated = busy::while_busy(
            &work_dir,
            Phase::Spawning,
            BusyOp::BriefGeneration,
            stage_id,
            || self.regenerate_resumed_signal(stage_id, session),
        );
        if let Err(error) = regenerated {
            tracing::warn!(stage = %stage_id, session = %session.id, error = %format!("{error:#}"),
                "could not rewrite the signal of a session resumed after its verdict");
        }
        if let Err(error) = self.mark_graph_executing(stage_id) {
            tracing::warn!(stage = %stage_id, error = %format!("{error:#}"),
                "could not bring the graph node of a resumed stage to Executing");
        }
    }

    /// `generate_signal_with_skills` for the same session, which publishes to
    /// the same `signals/<session-id>.md`.
    fn regenerate_resumed_signal(&self, stage_id: &str, session: &Session) -> anyhow::Result<()> {
        let stage = self.load_stage(stage_id)?;
        anyhow::ensure!(
            stage.status == StageStatus::Executing
                && stage.session.as_deref() == Some(session.id.as_str()),
            "stage '{stage_id}' no longer runs session '{}'",
            session.id
        );
        let worktree = self.resumed_worktree(stage_id)?;
        let deps = get_dependency_status(&stage, &self.graph);
        let handoff_file = find_continuation_handoff_name(stage_id, None, &self.config.work_dir)
            .ok()
            .flatten();
        generate_signal_with_skills(&SignalInputs {
            session,
            stage: &self.signal_stage(&stage),
            worktree: &worktree,
            dependencies_status: &deps,
            handoff_file: handoff_file.as_deref(),
            git_history: None,
            work_dir: &self.config.work_dir,
            skill_index: self.skill_index.as_ref(),
            detected_languages: &self.detected_languages,
        })?;
        Ok(())
    }

    /// The stage's worktree: the tracked one, else the one on disk.
    fn resumed_worktree(&self, stage_id: &str) -> anyhow::Result<Worktree> {
        if let Some(worktree) = self.active_worktrees.get(stage_id) {
            return Ok(worktree.clone());
        }
        let path = git::worktree::real_worktree_path(stage_id, &self.config.repo_root)?;
        anyhow::ensure!(path.is_dir(), "worktree {} is missing", path.display());
        let mut worktree = Worktree::new(
            stage_id.to_string(),
            path,
            git::branch_name_for_stage(stage_id),
        );
        worktree.mark_active();
        Ok(worktree)
    }
}

/// Tell the operator about a kept session the settled verdict could not take
/// down. The verdict is applied either way; the survivor needs a manual reset.
fn report_kept_retirement(stage_id: &str, dispute_id: u32, result: anyhow::Result<Vec<String>>) {
    match result {
        Ok(survivors) if survivors.is_empty() => {}
        Ok(survivors) => {
            clear_status_line();
            eprintln!(
                "Stage '{stage_id}' dispute {dispute_id}: session(s) {} survived the \
                 retirement kill after the verdict; take them down with \
                 'loom stage reset {stage_id} --kill-session'",
                survivors.join(", ")
            );
        }
        Err(error) => {
            clear_status_line();
            eprintln!(
                "Stage '{stage_id}' dispute {dispute_id}: could not retire the session \
                 that waited for the verdict: {error:#}"
            );
        }
    }
}
