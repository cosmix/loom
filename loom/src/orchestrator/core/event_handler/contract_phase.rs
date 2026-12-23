//! Lifecycle of the contract writer that runs beside a v2 stage session.
//!
//! The stage session can implement while the companion writes contracts.
//! A freeze retires the writer alone. An unfrozen writer that exits is
//! replaced up to [`MAX_CONTRACT_RESPAWNS`] times. Exhausting the budget
//! ends both sessions and moves the stage to human review.
//!
//! Manual mode polls no monitor, so its tick retires frozen writers itself.

use anyhow::Result;
use colored::Colorize;

use crate::fs::session_files::{load_session_exact, mark_session_terminal_reason};
use crate::git;
use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::models::worktree::Worktree;
use crate::orchestrator::monitor::heartbeat::cleanup_contract_heartbeat_of;
use crate::orchestrator::signals::remove_signal;
use crate::orchestrator::terminal::launch::{session_process_status, SessionProcessStatus};
use crate::verify::contracts::refusal::end_wait;
use crate::verify::contracts::store::load_freeze;

use super::super::companion::retire_contract_session;
use super::super::contract_budget::{
    charge_contract_respawn, request_contract_review, MAX_CONTRACT_RESPAWNS,
};
use super::super::stage_spawn::AgentKind;
use super::super::{clear_status_line, Orchestrator};

impl Orchestrator {
    /// Retire frozen writers in manual mode, where no monitor raises
    /// `ContractPhaseFinished`. Auto mode leaves retirement to the monitor.
    pub(in crate::orchestrator::core) fn retire_frozen_writers(&mut self) {
        if !self.config.manual_mode {
            return;
        }
        let frozen: Vec<(String, String)> = self
            .graph
            .all_nodes()
            .into_iter()
            .filter(|node| {
                matches!(
                    node.status,
                    StageStatus::Executing | StageStatus::WaitingForInput
                )
            })
            .filter_map(|node| {
                let writer = self.frozen_contract_writer(&node.id)?;
                Some((node.id.clone(), writer))
            })
            .collect();
        for (stage_id, session_id) in frozen {
            if let Err(error) = self.on_contract_phase_finished(&stage_id, &session_id) {
                clear_status_line();
                tracing::error!(
                    stage_id = %stage_id,
                    %error,
                    "Failed to retire a frozen contract writer"
                );
            }
        }
    }

    /// The contract session `stage_id` still runs once its contracts are
    /// frozen, the condition the monitor raises `ContractPhaseFinished` on.
    fn frozen_contract_writer(&self, stage_id: &str) -> Option<String> {
        let stage = match self.load_stage(stage_id) {
            Ok(stage) => stage,
            Err(error) => {
                tracing::warn!(
                    stage_id = %stage_id,
                    %error,
                    "Cannot read the stage; the contract phase stays open"
                );
                return None;
            }
        };
        let session_id = stage.unit_record.contract_session?;
        match load_freeze(&self.config.work_dir, stage_id) {
            Ok(frozen) => frozen.map(|_| session_id),
            Err(error) => {
                tracing::warn!(
                    stage_id = %stage_id,
                    %error,
                    "Cannot read the contract freeze record; the contract phase stays open"
                );
                None
            }
        }
    }

    /// Retire the writer after a freeze. A surviving writer keeps its slot
    /// until the next poll retries the kill.
    pub(super) fn on_contract_phase_finished(
        &mut self,
        stage_id: &str,
        session_id: &str,
    ) -> Result<()> {
        let Some((_, contract)) = self.current_contract_session(stage_id, session_id)? else {
            return Ok(());
        };
        if !self.retire_contract_writer(stage_id, contract)? {
            return Ok(());
        }
        retire_contract_session(self, stage_id)?;
        println!("  Contracts frozen: {stage_id}");
        Ok(())
    }

    /// Retire the writer while leaving the stage's host jobs running.
    /// A hand-started writer with no PID identity is released to the operator.
    fn retire_contract_writer(&mut self, stage_id: &str, contract: Session) -> Result<bool> {
        let unlaunched = self.config.manual_mode
            && session_process_status(&self.config.work_dir, &contract)
                == SessionProcessStatus::Missing;
        if unlaunched {
            self.release_manual_contract_writer(stage_id, &contract)?;
            return Ok(true);
        }
        let survivors = self.kill_agents(stage_id, vec![contract], SessionExitReason::Completed)?;
        if survivors.is_empty() {
            return Ok(true);
        }
        clear_status_line();
        eprintln!(
            "{} stage '{stage_id}' froze its contracts, but its contract agent(s) {} \
             survived the kill. The writer is retired again at the next poll.",
            "CONTRACT RETIREMENT DEFERRED:".yellow().bold(),
            survivors.join(", ")
        );
        Ok(false)
    }

    /// Close the record of a contract writer loom did not launch, drop its
    /// signal and tracked entry, and tell the operator to end it. The record
    /// ends as automatic retirement leaves it: left in progress, every
    /// later takedown of the stage would find it and, with no identity to
    /// probe, call it a survivor.
    fn release_manual_contract_writer(&mut self, stage_id: &str, contract: &Session) -> Result<()> {
        mark_session_terminal_reason(
            &self.config.work_dir,
            &contract.id,
            SessionStatus::ContextExhausted,
            SessionExitReason::Completed,
        )?;
        self.forget_contract_session(stage_id, &contract.id);
        clear_status_line();
        println!(
            "{} stage '{stage_id}' froze its contracts. Loom did not launch contract session \
             '{}' and cannot end it. Exit that Claude session.",
            "CONTRACT RETIREMENT:".yellow().bold(),
            contract.id
        );
        Ok(())
    }

    /// Replace a contract writer whose process is gone without a freeze, or,
    /// once [`MAX_CONTRACT_RESPAWNS`] replacements have been handed out, stop
    /// and move the stage to `NeedsHumanReview`.
    pub(super) fn on_contract_session_ended(
        &mut self,
        stage_id: &str,
        session_id: &str,
    ) -> Result<()> {
        // A busy lock defers this report to the next poll, so it comes before
        // the charge: a replacement that did not start must not spend budget.
        let work_dir = self.config.work_dir.clone();
        let _admission = crate::fs::stage_admission::lock_for_daemon(&work_dir, stage_id)?;
        if self
            .current_contract_session(stage_id, session_id)?
            .is_none()
        {
            return Ok(());
        }
        if load_freeze(&work_dir, stage_id)?.is_some() {
            // A freeze takes precedence over replacement.
            return Ok(());
        }
        // The writer stays tracked until the charge or the escalation succeeds:
        // forgotten earlier, the next tick would launch an unpaid replacement.
        let Some(attempt) = charge_contract_respawn(&work_dir, stage_id)? else {
            self.escalate_contract_phase(stage_id, session_id)?;
            self.forget_contract_session(stage_id, session_id);
            return Ok(());
        };
        self.forget_contract_session(stage_id, session_id);
        // This exit is paid for. A replacement that fails before the stage
        // names it must not leave the ended writer to be reported again.
        let stage = self.update_stage(stage_id, |current| {
            let named = &mut current.unit_record.contract_session;
            if named.as_deref() == Some(session_id) {
                *named = None;
            }
            Ok(())
        })?;
        clear_status_line();
        eprintln!(
            "Contract session '{session_id}' of stage '{stage_id}' ended without freezing its \
             contracts; starting replacement {attempt} of {MAX_CONTRACT_RESPAWNS}."
        );
        self.spawn_on_stage_worktree(stage, AgentKind::Contract)
    }

    /// The stage and the contract session a report names, re-read from disk:
    /// the stage must still be `Executing` or `WaitingForInput` and name
    /// `session_id` as its contract writer.
    fn current_contract_session(
        &self,
        stage_id: &str,
        session_id: &str,
    ) -> Result<Option<(Stage, Session)>> {
        let stage = self.load_stage(stage_id)?;
        let assigned = matches!(
            stage.status,
            StageStatus::Executing | StageStatus::WaitingForInput
        ) && stage.unit_record.contract_session.as_deref() == Some(session_id);
        let session = if assigned {
            load_session_exact(&self.config.work_dir, session_id)?
        } else {
            None
        };
        let current = session.filter(|session| {
            session.session_type == SessionType::Contract
                && session.stage_id.as_deref() == Some(stage_id)
        });
        if current.is_none() {
            tracing::debug!(
                stage_id = %stage_id,
                session_id = %session_id,
                "Dropping a contract-phase report: the stage no longer runs that contract session"
            );
        }
        Ok(current.map(|session| (stage, session)))
    }

    /// Drop the tracked writer, its heartbeat and its signal. The caller settles
    /// its stage slot.
    fn forget_contract_session(&mut self, stage_id: &str, session_id: &str) {
        if self
            .contract_sessions
            .get(stage_id)
            .is_some_and(|tracked| tracked.id == session_id)
        {
            self.contract_sessions.remove(stage_id);
        }
        cleanup_contract_heartbeat_of(&self.config.work_dir, stage_id, session_id);
        self.monitor.forget_contract_heartbeat(stage_id);
        if let Err(e) = remove_signal(session_id, &self.config.work_dir) {
            eprintln!("Warning: Failed to remove signal for session '{session_id}': {e}");
        }
    }

    /// Every replacement contract writer has ended without freezing: stop
    /// spawning and wait for a human.
    pub(in crate::orchestrator::core) fn escalate_contract_phase(
        &mut self,
        stage_id: &str,
        session_id: &str,
    ) -> Result<()> {
        let can_escalate = |stage: &Stage| {
            matches!(
                stage.status,
                StageStatus::Executing | StageStatus::WaitingForInput
            ) && stage
                .unit_record
                .contract_session
                .as_deref()
                .is_none_or(|writer| writer == session_id)
        };
        if !can_escalate(&self.load_stage(stage_id)?) {
            return Ok(());
        }
        let agents = self
            .active_sessions
            .get(stage_id)
            .cloned()
            .into_iter()
            .collect();
        let survivors = self.take_down_agents(stage_id, agents, SessionExitReason::Completed)?;
        for survivor in survivors {
            eprintln!(
                "Warning: Stage session '{survivor}' of stage '{stage_id}' may still be running. \
                 Exit that session."
            );
        }
        self.active_sessions.remove(stage_id);
        self.update_stage(stage_id, |stage| {
            if !can_escalate(stage) {
                return Ok(());
            }
            if stage.status == StageStatus::WaitingForInput {
                end_wait(stage)?;
            }
            request_contract_review(stage)
        })?;
        Ok(())
    }

    /// Spawn into the stage's existing worktree while holding the admission
    /// lock. After a restart, recover the worktree path from disk. A missing
    /// worktree is a writer launch that failed: it is charged to the writer's
    /// budget and the stage is not blocked.
    pub(in crate::orchestrator::core) fn spawn_on_stage_worktree(
        &mut self,
        stage: Stage,
        kind: AgentKind,
    ) -> Result<()> {
        let current = self.load_stage(&stage.id)?;
        if !matches!(
            current.status,
            StageStatus::Executing | StageStatus::WaitingForInput
        ) || current.unit_record.contract_session != stage.unit_record.contract_session
        {
            return Ok(());
        }
        let stage = current;
        let worktree = match self.active_worktrees.get(&stage.id) {
            Some(worktree) => worktree.clone(),
            None => {
                let found = git::worktree::real_worktree_path(&stage.id, &self.config.repo_root)
                    .map_err(|error| format!("{error:#}"))
                    .and_then(|path| match path.is_dir() {
                        true => Ok(path),
                        false => Err(format!("its worktree {} is missing", path.display())),
                    });
                let path = match found {
                    Ok(path) => path,
                    Err(reason) => {
                        let ended = stage.unit_record.contract_session.as_deref();
                        let ended = ended.unwrap_or_default();
                        self.settle_unlaunched_writer(&stage.id, ended, &reason);
                        return Ok(());
                    }
                };
                let branch = git::branch_name_for_stage(&stage.id);
                let mut worktree = Worktree::new(stage.id.clone(), path, branch);
                worktree.mark_active();
                worktree
            }
        };
        self.spawn_stage_agent(stage, worktree, None, kind)
            .map(|_| ())
    }
}

#[cfg(test)]
#[path = "contract_phase_tests.rs"]
mod tests;
