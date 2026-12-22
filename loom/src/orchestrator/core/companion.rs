//! The contract writer that runs beside a stage session.
//!
//! A v2 standard stage whose contracts are not frozen has two agents in one
//! worktree: the `Stage` session, named by `stage.session` and tracked in
//! `active_sessions`, and the `Contract` session, named by
//! `stage.unit_record.contract_session` and tracked in `contract_sessions`.
//! This module owns the second slot: the test before a writer is launched, the
//! launch itself, and what a launch that fails costs. A writer that cannot
//! start never blocks its stage: the stage session is at work in it.

use std::path::Path;

use anyhow::{ensure, Result};

use crate::fs::stage_admission::lock_for_daemon;
use crate::models::session::{Session, SessionType};
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::models::worktree::Worktree;
use crate::orchestrator::session_registry::{
    assigned_session_is_live_admitted, in_progress_sessions_for_stage,
};
use crate::orchestrator::signals::remove_signal;
use crate::verify::contracts::store::load_freeze;

use super::clear_status_line;
use super::contract_budget::{charge_contract_respawn, MAX_CONTRACT_RESPAWNS};
use super::orchestrator::Orchestrator;
use super::stage_spawn::AgentKind;

/// Whether `stage`'s version, type and contracts give it a contract writer
/// until its contracts are frozen.
pub(super) fn has_contract_phase(stage: &Stage) -> bool {
    stage.plan_version == 2
        && stage.stage_type == StageType::Standard
        && !stage.contracts.is_empty()
}

/// Whether `stage` still needs its contract writer. A freeze record that
/// cannot be read answers false: a second freeze must not be started over one
/// that may exist.
pub(crate) fn needs_contract_writer(stage: &Stage, work_dir: &Path) -> bool {
    has_contract_phase(stage) && matches!(load_freeze(work_dir, &stage.id), Ok(None))
}

/// Track `session` as the writer beside `stage_id`'s stage session.
pub(crate) fn track_contract_session(orch: &mut Orchestrator, stage_id: &str, session: Session) {
    orch.contract_sessions.insert(stage_id.to_string(), session);
}

/// Forget `stage_id`'s writer, in the map and in the stage record. It kills
/// nothing: the caller has ended the writer or released it to the operator.
///
/// A daemon that restarted tracks no writer. The stage record is then the only
/// handle left, and whatever it names is the writer that was retired.
pub(crate) fn retire_contract_session(orch: &mut Orchestrator, stage_id: &str) -> Result<()> {
    let retired = orch.contract_sessions.remove(stage_id);
    orch.update_stage(stage_id, |stage| {
        let named = &mut stage.unit_record.contract_session;
        if retired
            .as_ref()
            .is_none_or(|session| named.as_ref() == Some(&session.id))
        {
            *named = None;
        }
        Ok(())
    })?;
    crate::orchestrator::monitor::heartbeat::cleanup_contract_heartbeat(
        &orch.config.work_dir,
        stage_id,
    );
    orch.monitor.forget_contract_heartbeat(stage_id);
    Ok(())
}

/// The tracked writer the stage record names. Its process is not probed.
pub(crate) fn live_contract_session<'a>(
    orch: &'a Orchestrator,
    stage_id: &str,
) -> Option<&'a Session> {
    let tracked = orch.contract_sessions.get(stage_id)?;
    let stage = orch.load_stage(stage_id).ok()?;
    (stage.unit_record.contract_session.as_ref() == Some(&tracked.id)).then_some(tracked)
}

/// Whether the stage file says a stage session is out, working or waiting.
fn has_stage_session(stage: &Stage) -> bool {
    is_running(&stage.status) && stage.session.is_some()
}

fn is_running(status: &StageStatus) -> bool {
    matches!(
        status,
        StageStatus::Executing | StageStatus::WaitingForInput
    )
}

impl Orchestrator {
    /// The one test before a contract writer is launched. `stage` was read
    /// under the stage's admission lock, which the caller still holds.
    ///
    /// A writer outlives the stage session it started beside, and the daemon:
    /// one found alive on disk is tracked and named again instead of doubled.
    pub(super) fn writer_to_launch(&mut self, stage: &Stage) -> bool {
        if !has_stage_session(stage) || !needs_contract_writer(stage, &self.config.work_dir) {
            return false;
        }
        if live_contract_session(self, &stage.id).is_some() {
            return false;
        }
        match self.live_writer_on_disk(stage) {
            Ok(None) => true,
            Ok(Some(writer)) => {
                self.readopt_writer(&stage.id, writer);
                false
            }
            Err(error) => {
                tracing::debug!(
                    stage_id = %stage.id,
                    error = %format!("{error:#}"),
                    "Cannot tell whether a contract writer still runs; asking again next tick"
                );
                false
            }
        }
    }

    /// The live contract writer of `stage` by its session record: the one the
    /// stage names, else the newest. An error while a record is too young to
    /// judge or cannot be read.
    ///
    /// Only `Contract` records are probed. The stage session launched a moment
    /// ago may have no PID identity yet, which says nothing about a writer.
    fn live_writer_on_disk(&self, stage: &Stage) -> Result<Option<Session>> {
        let work_dir = &self.config.work_dir;
        let mut live = Vec::new();
        for session in in_progress_sessions_for_stage(work_dir, &stage.id)? {
            if session.session_type == SessionType::Contract
                && assigned_session_is_live_admitted(work_dir, &stage.id, &session.id)?
            {
                live.push(session);
            }
        }
        let named = stage.unit_record.contract_session.as_ref();
        Ok(live
            .into_iter()
            .max_by_key(|session| (Some(&session.id) == named, session.created_at)))
    }

    /// Name a live writer the daemon does not hold in the stage record, then
    /// track it. A failed update leaves it untracked for the next tick.
    fn readopt_writer(&mut self, stage_id: &str, writer: Session) {
        let named = self.update_stage(stage_id, |stage| {
            ensure!(is_running(&stage.status), "the stage is {:?}", stage.status);
            stage.unit_record.contract_session = Some(writer.id.clone());
            Ok(())
        });
        match named {
            Ok(_) => track_contract_session(self, stage_id, writer),
            Err(error) => tracing::warn!(
                stage_id = %stage_id,
                session_id = %writer.id,
                error = %format!("{error:#}"),
                "Cannot name the running contract writer in its stage; trying again next tick"
            ),
        }
    }

    /// Name the writer in the stage record and change nothing else: a writer
    /// replaced while the stage waits for the operator must not end that wait,
    /// and an operator hold is on launches of the stage, which already runs.
    ///
    /// A stage that stopped running since it was read gets no writer, and the
    /// budget is not charged for it.
    pub(super) fn name_contract_writer(
        &mut self,
        stage_id: &str,
        session_id: &str,
    ) -> Option<Stage> {
        let mut stopped = false;
        let named = self.update_stage(stage_id, |current| {
            stopped = !is_running(&current.status);
            ensure!(!stopped, "the stage is {:?}", current.status);
            current.unit_record.contract_session = Some(session_id.to_string());
            Ok(())
        });
        match named {
            Ok(stage) => Some(stage),
            Err(error) if stopped => {
                tracing::debug!(stage_id = %stage_id, %error, "Contract writer not launched");
                self.discard_write_ahead_record(session_id);
                None
            }
            Err(e) => {
                let reason = format!("Failed to name the contract writer in its stage: {e:#}");
                self.writer_launch_failed(stage_id, session_id, &reason);
                None
            }
        }
    }

    /// Launch the writer beside the stage session `start_worktree_stage` just
    /// launched. Contained: the stage has started whatever happens here, and
    /// [`Self::respawn_missing_writers`] tries again.
    pub(super) fn start_writer_beside(&mut self, stage_id: &str, worktree: Worktree) {
        let launched = self.load_stage(stage_id).and_then(|stage| {
            if self.writer_to_launch(&stage) {
                self.spawn_stage_agent(stage, worktree, None, AgentKind::Contract)?;
            }
            Ok(())
        });
        if let Err(error) = launched {
            report_missing_writer(stage_id, &error);
        }
    }

    /// Undo a writer launch that failed before a writer ran, and charge it to
    /// the stage's respawn budget. The stage and its session stay as they are
    /// until the budget is spent; then the stage waits for a human.
    pub(super) fn writer_launch_failed(&mut self, stage_id: &str, session_id: &str, reason: &str) {
        self.discard_write_ahead_record(session_id);
        if let Err(error) = remove_signal(session_id, &self.config.work_dir) {
            eprintln!("Warning: Failed to remove signal for session '{session_id}': {error:#}");
        }
        self.settle_unlaunched_writer(stage_id, session_id, reason);
    }

    /// Charge a writer launch that left nothing behind. `session_id` is the
    /// writer the stage may still name, empty when it names none.
    pub(super) fn settle_unlaunched_writer(
        &mut self,
        stage_id: &str,
        session_id: &str,
        reason: &str,
    ) {
        clear_status_line();
        eprintln!("Contract writer of stage '{stage_id}' did not start: {reason}");
        if let Err(error) = self.charge_failed_launch(stage_id, session_id) {
            tracing::error!(
                stage_id = %stage_id,
                session_id = %session_id,
                error = %format!("{error:#}"),
                "Cannot settle a contract writer that did not start"
            );
        }
    }

    /// End a running writer whose record could not be updated, and settle its
    /// launch as failed. One that may have outlived the kill keeps its
    /// write-ahead record and its place in the stage: without them the next
    /// tick would start a second writer beside it, with them it finds this one.
    pub(super) fn end_unrecorded_writer(
        &mut self,
        stage_id: &str,
        spawned: &Session,
        reason: &str,
    ) {
        // The liveness probe decides, not the kill's return value.
        let killed = self.backend.kill_session(spawned);
        let gone = self
            .backend
            .wait_session_gone(spawned, self.config.kill_confirm_timeout);
        if matches!(gone, Ok(true)) {
            return self.writer_launch_failed(stage_id, &spawned.id, reason);
        }
        tracing::error!(
            stage_id = %stage_id,
            session_id = %spawned.id,
            ?killed,
            ?gone,
            reason,
            "A contract writer may have outlived its kill; the next tick looks for it"
        );
    }

    fn charge_failed_launch(&mut self, stage_id: &str, session_id: &str) -> Result<()> {
        // The slot is cleared first: a charge that fails must not leave the
        // stage naming a session that was discarded.
        let stage = self.update_stage(stage_id, |stage| {
            let named = &mut stage.unit_record.contract_session;
            if named.as_deref() == Some(session_id) {
                *named = None;
            }
            Ok(())
        })?;
        if let Some(attempt) = charge_contract_respawn(&self.config.work_dir, stage_id)? {
            eprintln!(
                "Its launch is tried again: {attempt} of {MAX_CONTRACT_RESPAWNS} retries spent."
            );
            return Ok(());
        }
        // A launch that failed before its id was recorded leaves the stage
        // naming the writer it was to replace, and the escalation acts only on
        // the writer the stage names.
        let named = stage.unit_record.contract_session;
        self.escalate_contract_phase(stage_id, named.as_deref().unwrap_or(session_id))
    }

    /// Launch the writer of every running stage that has none: its launch
    /// failed, was deferred, or a restarted daemon found it dead. The launch is
    /// uncharged; one that fails is charged by [`Self::writer_launch_failed`].
    pub(super) fn respawn_missing_writers(&mut self) {
        let running: Vec<String> = self
            .graph
            .all_nodes()
            .into_iter()
            .filter(|node| is_running(&node.status))
            .map(|node| node.id.clone())
            .collect();
        for stage_id in running {
            if let Err(error) = self.respawn_missing_writer(&stage_id) {
                report_missing_writer(&stage_id, &error);
            }
        }
    }

    fn respawn_missing_writer(&mut self, stage_id: &str) -> Result<()> {
        let work_dir = self.config.work_dir.clone();
        if !needs_contract_writer(&self.load_stage(stage_id)?, &work_dir) {
            return Ok(());
        }
        let _admission = match lock_for_daemon(&work_dir, stage_id) {
            Ok(lock) => lock,
            Err(error) => {
                tracing::debug!(stage_id = %stage_id, %error, "Contract writer check deferred");
                return Ok(());
            }
        };
        // The graph node can lag the file inside one tick, and the file may
        // have changed before the lock was taken: the file decides.
        let stage = self.load_stage(stage_id)?;
        if !self.writer_to_launch(&stage) {
            return Ok(());
        }
        self.spawn_on_stage_worktree(stage, AgentKind::Contract)
    }
}

fn report_missing_writer(stage_id: &str, error: &anyhow::Error) {
    clear_status_line();
    tracing::error!(
        stage_id = %stage_id,
        error = %format!("{error:#}"),
        "Failed to launch the contract writer; trying again next tick"
    );
}

#[cfg(test)]
#[path = "companion_tests.rs"]
mod tests;
