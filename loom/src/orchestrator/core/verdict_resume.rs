//! Keeping the disputing session that waits for its verdict.
//!
//! A session blocked in `loom stage verdict --wait` holds the verdict-wait
//! lease in its scratch directory. At apply time, under the dispute claim,
//! the daemon keeps such a session instead of retiring it: a verdict that
//! re-queues the stage resumes it (`Stage::resume_from_verdict`), and every
//! other outcome that leaves the stage settled retires it afterwards, still
//! under the claim. See `apply_one_verdict` for the order.

use chrono::Utc;

use crate::fs::verdict_wait_lease::{self, LeaseProbe};
use crate::git;
use crate::handoff::find_continuation_handoff_name;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::StageStatus;
use crate::models::worktree::Worktree;
use crate::orchestrator::adjudication::unapplied_dispute_count;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::monitor::heartbeat::ActivityKind;
use crate::orchestrator::monitor::{heartbeat_path, read_heartbeat, write_heartbeat, Heartbeat};
use crate::orchestrator::signals::{generate_signal_with_skills, SignalInputs};
use crate::orchestrator::terminal::launch::session_scratch_dir;
use crate::orchestrator::tick::Phase;

use super::super::stage_executor::get_dependency_status;
use super::super::{clear_status_line, Orchestrator};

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
        if session.id != named
            || session.session_type != SessionType::Stage
            || session.status != SessionStatus::Running
        {
            return None;
        }
        // One probe: an error is doubt, and doubt means today's retirement.
        if !self.backend.is_session_alive(&session).unwrap_or(false) {
            return None;
        }
        let scratch = session_scratch_dir(&self.config.work_dir, &session.id).ok()?;
        (verdict_wait_lease::probe(&scratch, stage_id, &session.id) == LeaseProbe::Held)
            .then_some(session)
    }

    /// After an apply attempt with a kept session, still under the dispute claim. Reloads the
    /// stage: `Executing` naming the session -> refresh its heartbeat and return it;
    /// `NeedsAdjudication` with `unapplied_dispute_count == 0`, `NeedsHumanReview`, or
    /// `Queued` (a hold written after the probe), naming it ->
    /// `retire_stage_agents(stage_id, <that status>)`, reporting survivors as
    /// `retire_agents_for_verdict` does; otherwise nothing.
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
        let settled = match stage.status {
            StageStatus::Executing => {
                self.refresh_resume_heartbeat(stage_id, &kept.id);
                return Some(kept.clone());
            }
            StageStatus::NeedsAdjudication => {
                unapplied_dispute_count(&self.config.work_dir, &stage) == 0
            }
            StageStatus::NeedsHumanReview | StageStatus::Queued => true,
            _ => false,
        };
        if settled {
            let result = self.retire_stage_agents(stage_id, stage.status.clone());
            report_kept_retirement(stage_id, dispute_id, result);
        }
        None
    }

    /// The resumed session's heartbeat shows progress now, so the silence
    /// watchdog measures from the resume and the watcher clears a hung latch.
    fn refresh_resume_heartbeat(&self, stage_id: &str, session_id: &str) {
        let work_dir = &self.config.work_dir;
        let now = Utc::now();
        let heartbeat = match read_heartbeat(&heartbeat_path(work_dir, stage_id)) {
            Ok(mut heartbeat) if heartbeat.session_id == session_id => {
                heartbeat.timestamp = now;
                heartbeat.progress_at = Some(now);
                heartbeat.activity_kind = Some(ActivityKind::Progress);
                heartbeat
            }
            _ => Heartbeat::new(stage_id.to_string(), session_id.to_string())
                .with_activity("resumed after a verdict".to_string()),
        };
        if let Err(error) = write_heartbeat(work_dir, &heartbeat) {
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
            stage: &stage,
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
        let path = git::get_worktree_path(stage_id, &self.config.repo_root);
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
