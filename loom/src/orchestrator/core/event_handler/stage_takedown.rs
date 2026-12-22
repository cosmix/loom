//! Taking every agent off a stage, and proving none survived.
//!
//! Split out of `event_handler` to keep that file inside the size limit. The
//! handoff paths call in here; nothing else does.

use std::collections::HashSet;

use anyhow::{Context, Result};

use crate::fs::session_files::mark_session_terminal_reason;
use crate::handoff::HandoffOrigin;
use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::session_registry::{
    identityless_record_is_dead, in_progress_sessions_for_stage, Admission,
};
use crate::orchestrator::signals::remove_signal;
use crate::orchestrator::terminal::launch::{session_process_status, SessionProcessStatus};

use super::super::Orchestrator;
use super::takedown_evidence::{include_assigned_session, retain_missing_identity};
use super::takedown_jobs::HostJobs;

impl Orchestrator {
    /// The agents of the stage session's handoff or stall, gathered from the
    /// daemon's map and the `Running`/`Spawning` records on disk. The named
    /// contract writer stays at work across a requeue and is found at the next
    /// start. A park takes it down separately.
    ///
    /// `active_sessions` is in-memory only and is NOT rebuilt when the daemon
    /// restarts (see `Orchestrator::new`), so a missing map entry is no evidence
    /// that nothing is running — after a restart the recovered stage's original
    /// agent is still there with no entry to its name. The records on disk
    /// outlive the daemon. Unlike the executor's liveness-filtered scan, this
    /// takes dead in-progress records too: a dead record is still an unresolved
    /// deliberate handoff until this takedown confirms it gone and persists
    /// `ContextExhausted`.
    ///
    /// The stage's assigned session is the final authority. If neither source
    /// above contains it, its exact record must still be probed even when its
    /// workflow status is terminal: `Completed` is persisted before the agent
    /// necessarily exits. No record at all is uncertainty, not proof of
    /// absence, and therefore fails closed instead of re-queueing a possible
    /// second writer.
    fn stage_agents(&self, stage_id: &str, expected_session_id: &str) -> Result<Vec<Session>> {
        let mut agents: Vec<Session> = self
            .active_sessions
            .get(stage_id)
            .cloned()
            .into_iter()
            .collect();
        let persisted = in_progress_sessions_for_stage(&self.config.work_dir, stage_id)
            .with_context(|| format!("discovering every session attached to stage '{stage_id}'"))?;
        let tracked: HashSet<String> = agents.iter().map(|s| s.id.clone()).collect();
        agents.extend(
            persisted
                .into_iter()
                .filter(|session| !tracked.contains(&session.id)),
        );

        let stage = self.load_stage(stage_id)?;
        anyhow::ensure!(
            stage.session.as_deref() == Some(expected_session_id),
            "stage '{stage_id}' moved from handoff session '{expected_session_id}' to {:?}; \
             refusing to take down the newer assignment",
            stage.session
        );
        anyhow::ensure!(
            stage.status == StageStatus::NeedsHandoff,
            "stage '{stage_id}' moved out of NeedsHandoff to {:?}; refusing destructive takedown",
            stage.status
        );
        let writer_id = stage.unit_record.contract_session.as_deref();
        anyhow::ensure!(
            writer_id != Some(expected_session_id),
            "stage '{stage_id}' assigns '{expected_session_id}' to both session slots"
        );
        agents.retain(|session| writer_id != Some(session.id.as_str()));
        include_assigned_session(
            &mut agents,
            stage_id,
            expected_session_id,
            &self.config.work_dir,
        )?;
        Ok(agents)
    }

    /// Persist a session the takedown confirmed gone as `ContextExhausted`.
    ///
    /// Without this the record stays `Running` with a dead PID, and the next
    /// poll reads the vanished process as a CRASH: `exited_after_stage_finished`
    /// forgives only `Completed`/`MergeConflict`/`MergeBlocked` and a `Blocked`
    /// stage with no `failure_info`, so a routine ceiling handoff (`NeedsHandoff`)
    /// files a crash report, charges the stage's retry budget
    /// and can block the stage outright when the respawn is declined. It is
    /// also what the comment below already assumes when it calls such a record
    /// no longer live.
    ///
    /// The status is DECLARED, not transitioned. The takedown also kills agents
    /// that never reached `Running`, and `Spawning -> ContextExhausted` is not a
    /// legal transition (`models/session/transitions.rs`), so routing this
    /// through `try_mark_context_exhausted` would refuse exactly the record this
    /// exists to remove and leave it non-terminal. `Handlers::mark_session_terminal_reason`
    /// states a status the same way, for the same reason.
    ///
    /// `Crashed` — the only other terminal status a `Spawning` record may
    /// legally take — is deliberately NOT used: Detection writes a crash report
    /// and emits `SessionCrashed` for any observed transition INTO `Crashed`
    /// (`monitor/session_events.rs`), and since the stage still names this
    /// session that event blocks the stage and charges its retry budget. That is
    /// the very failure this function exists to prevent. `ContextExhausted` is
    /// terminal AND silent, which is what a deliberate takedown wants; it is
    /// read as "the governor took this agent off the stage", not as a claim
    /// about how much context the agent had actually used.
    ///
    /// A session already in a terminal state keeps the status it earned. The
    /// canonical helper re-reads under the session-directory lock, so this
    /// stale liveness snapshot cannot overwrite a newer heartbeat or terminal
    /// state. A write failure is fatal to this handoff: re-queueing with
    /// `Running` still on disk would turn the deliberate exit into a crash on
    /// the next poll.
    fn record_context_exhausted(&self, session: &Session, reason: SessionExitReason) -> Result<()> {
        mark_session_terminal_reason(
            &self.config.work_dir,
            &session.id,
            SessionStatus::ContextExhausted,
            reason,
        )
        .with_context(|| {
            format!(
                "persisting session '{}' as ContextExhausted before re-queue",
                session.id
            )
        })
    }

    /// Take down the stage session and its agents before requeueing, leaving
    /// the named contract writer to continue. Return the ids of any survivors.
    pub(super) fn take_down_stage_agents(
        &mut self,
        stage_id: &str,
        expected_session_id: &str,
        reason: SessionExitReason,
    ) -> Result<Vec<String>> {
        let agents = self.stage_agents(stage_id, expected_session_id)?;
        self.take_down_agents(stage_id, agents, reason)
    }

    /// Kill every session in `agents`, all understood to belong to
    /// `stage_id`; return the ids of any that are still alive afterwards.
    ///
    /// Split out of `take_down_stage_agents` so a caller that has already
    /// assembled its own agent list (see `retire_stage_agents`, which excludes
    /// the stage's adjudication and merge sessions) can drive the same kill
    /// loop without going through the `NeedsHandoff`-only lookup in
    /// `stage_agents`.
    pub(super) fn take_down_agents(
        &mut self,
        stage_id: &str,
        agents: Vec<Session>,
        reason: SessionExitReason,
    ) -> Result<Vec<String>> {
        self.cancel_host_job(stage_id, HostJobs::Cancel);
        self.kill_agents(stage_id, agents, reason)
    }

    /// The kill loop shared by stage and writer takedowns. The caller decides
    /// whether to cancel the stage's host jobs.
    pub(super) fn kill_agents(
        &mut self,
        stage_id: &str,
        agents: Vec<Session>,
        reason: SessionExitReason,
    ) -> Result<Vec<String>> {
        let mut survivors = Vec::new();
        for session in &agents {
            let identity_was_missing = self.identity_evidence_missing(session);
            if let Err(e) = self.backend.kill_session(session) {
                eprintln!("Warning: Failed to kill session '{}': {e}", session.id);
            }
            if retain_missing_identity(identity_was_missing, session, &mut survivors) {
                continue;
            }
            // The liveness probe decides, not the kill's return value: a kill
            // that reported an error may still have taken the agent down, and
            // one that reported success may not have (`TmuxBackend::kill_session`
            // returns `Ok` unconditionally).
            if self.confirm_session_gone(session)? {
                self.record_context_exhausted(session, reason)?;
                if let Err(e) = remove_signal(&session.id, &self.config.work_dir) {
                    eprintln!(
                        "Warning: Failed to remove signal for session '{}': {e}",
                        session.id
                    );
                }
            } else {
                survivors.push(session.id.clone());
            }
        }

        // Keep the daemon's handle on a session that outlived its kill: dropping
        // it would leave the next attempt with nothing to find, since the record
        // this path already marked `ContextExhausted` no longer counts as live.
        // A tracked session not in `agents` (a resolver a block spares) keeps it too.
        let taken_down = |tracked: &Session| agents.iter().any(|a| a.id == tracked.id);
        if survivors.is_empty() && self.active_sessions.get(stage_id).is_some_and(taken_down) {
            self.active_sessions.remove(stage_id);
        }
        Ok(survivors)
    }

    /// Capture whether identity evidence existed BEFORE teardown. A
    /// backend may remove its PID file after a successful kill, but a
    /// record that started with no evidence cannot turn a false
    /// liveness answer into proof of death, until it is old enough
    /// that the orphan rule can: such a record must not wedge the stage.
    fn identity_evidence_missing(&self, session: &Session) -> bool {
        session_process_status(&self.config.work_dir, session) == SessionProcessStatus::Missing
            && !identityless_record_is_dead(
                &self.config.work_dir,
                session,
                Admission::Open,
                chrono::Utc::now(),
            )
    }

    /// Whether `session`'s process is gone, waiting up to
    /// `config.kill_confirm_timeout` for it.
    ///
    /// The teardown signals with SIGTERM and returns immediately
    /// (`process::terminate`), so an agent that is exiting exactly as asked
    /// still answers the liveness probe for a while. Deciding on the first
    /// probe would call every correctly-killed agent a survivor and leave every
    /// handed-off stage sitting in `NeedsHandoff` forever.
    ///
    /// The wait blocks the daemon's poll thread, and what it costs depends on
    /// the caller:
    /// - A takedown (`take_down_agents`) waits once per agent, one agent after
    ///   another, so N survivors cost N times the window.
    /// - `cleanup_stale_merge_session` runs on every tick while a stale writer
    ///   blocks the merge resolver. A writer that ignores SIGTERM costs the
    ///   full window on each of those ticks, with no end.
    ///
    /// Probing across ticks instead, so the poll thread never sleeps, is
    /// tracked in the follow-up linked from the PR that introduced this
    /// window.
    ///
    /// A probe error is uncertainty, not proof of death. Propagating it keeps
    /// the stage in `NeedsHandoff`, where an operator can retry safely without
    /// ever admitting a second writer to the worktree.
    pub(crate) fn confirm_session_gone(&self, session: &Session) -> Result<bool> {
        self.backend
            .wait_session_gone(session, self.config.kill_confirm_timeout)
            .with_context(|| {
                format!(
                    "confirming whether session '{}' survived takedown",
                    session.id
                )
            })
    }

    /// Retire every agent working `stage_id` before a verdict is applied to
    /// it.
    ///
    /// The agent that filed the dispute ended its turn by filing it: it is
    /// idle, has never read the amended criteria, and if left alive the
    /// executor adopts it instead of spawning a successor. Its handoff is
    /// written, it is killed, and `stage.session` is cleared once every
    /// agent is confirmed gone. The adjudication session judging the stage
    /// shares its `stage_id` and is never touched. Returns the ids of
    /// agents that survived the kill; the caller must not apply the verdict
    /// while any remain.
    pub(crate) fn retire_disputing_agents(&mut self, stage_id: &str) -> Result<Vec<String>> {
        self.retire_stage_agents(stage_id, StageStatus::NeedsAdjudication)
    }

    /// [`Self::retire_disputing_agents`] for a session that stopped waiting
    /// for the verdict completion: the daemon's run of it goes on.
    pub(in crate::orchestrator::core) fn retire_left_waiter(
        &mut self,
        stage_id: &str,
    ) -> Result<Vec<String>> {
        self.retire_agents(
            stage_id,
            StageStatus::NeedsAdjudication,
            HostJobs::KeepVerdictCompletion,
        )
    }

    /// Retire every agent working `stage_id` while it is in `expected`: write
    /// each a `Retired` handoff, kill it, and clear `stage.session` once every
    /// agent is confirmed gone, only if the stage is still in `expected`. A
    /// stage in any other status is left alone. Returns the surviving ids.
    pub(in crate::orchestrator::core) fn retire_stage_agents(
        &mut self,
        stage_id: &str,
        expected: StageStatus,
    ) -> Result<Vec<String>> {
        self.retire_agents(stage_id, expected, HostJobs::Cancel)
    }

    fn retire_agents(
        &mut self,
        stage_id: &str,
        expected: StageStatus,
        jobs: HostJobs,
    ) -> Result<Vec<String>> {
        let stage = self.load_stage(stage_id)?;
        if stage.status != expected {
            return Ok(Vec::new());
        }
        let agents = self.retirable_agents(stage_id, &stage)?;
        for agent in &agents {
            match self.monitor.handlers().ensure_context_handoff(
                agent,
                &stage,
                HandoffOrigin::Retired,
            ) {
                Ok(Some(path)) => {
                    eprintln!("Generated retirement handoff at: {}", path.display())
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(
                    stage = %stage_id,
                    session = %agent.id,
                    %error,
                    "could not write a retirement handoff for a stage agent",
                ),
            }
        }

        self.cancel_host_job(stage_id, jobs);
        let survivors = self.kill_agents(stage_id, agents, SessionExitReason::Replaced)?;
        if survivors.is_empty() {
            self.update_stage(stage_id, |s| {
                if s.status == expected {
                    s.release_session();
                }
                Ok(())
            })?;
        }
        Ok(survivors)
    }

    /// Every agent to retire from a stage: the in-memory tracked session (if
    /// any), every persisted `Running`/`Spawning` record for the stage not
    /// already present, and the records both session slots name. A verdict,
    /// block or spent refusal budget ends the whole attempt and releases both
    /// slots, so this includes the contract writer. Filters out the adjudication
    /// session judging the stage and the merge resolver working its branch:
    /// both share `stage_id` and survive this path.
    pub(in crate::orchestrator::core) fn retirable_agents(
        &self,
        stage_id: &str,
        stage: &Stage,
    ) -> Result<Vec<Session>> {
        let mut agents: Vec<Session> = self
            .active_sessions
            .get(stage_id)
            .cloned()
            .into_iter()
            .collect();
        let persisted = in_progress_sessions_for_stage(&self.config.work_dir, stage_id)
            .with_context(|| format!("discovering every session attached to stage '{stage_id}'"))?;
        let tracked: HashSet<String> = agents.iter().map(|s| s.id.clone()).collect();
        agents.extend(
            persisted
                .into_iter()
                .filter(|session| !tracked.contains(&session.id)),
        );
        if let Some(assigned_id) = stage.session.as_deref() {
            include_assigned_session(&mut agents, stage_id, assigned_id, &self.config.work_dir)?;
        }
        if let Some(writer_id) = stage.unit_record.contract_session.as_deref() {
            include_assigned_session(&mut agents, stage_id, writer_id, &self.config.work_dir)?;
        }
        Ok(agents
            .into_iter()
            .filter(|s| {
                !matches!(
                    s.session_type,
                    SessionType::Adjudication | SessionType::Merge
                )
            })
            .collect())
    }
}
