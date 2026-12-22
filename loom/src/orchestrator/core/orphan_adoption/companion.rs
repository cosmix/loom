//! The contract writer's half of daemon-restart recovery.
//!
//! A restarted daemon finds up to two agents per stage: the stage session named
//! by `stage.session` and the writer named by
//! `stage.unit_record.contract_session`. This module judges and settles the
//! writer. Its death never requeues the stage: the stage session keeps working,
//! and the tick launches a replacement (`respawn_missing_writers`).

use std::path::Path;

use anyhow::Result;
use chrono::Utc;

use crate::fs::session_files::load_session_exact;
use crate::fs::stage_admission::lock_for_daemon;
use crate::fs::stage_store::update_stage_at_path;
use crate::models::session::{Session, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::coherence::{is_worker_session_type, load_assigned_session};
use crate::orchestrator::monitor::heartbeat::cleanup_contract_heartbeat;
use crate::orchestrator::session_registry::{identityless_record_is_dead, Admission};
use crate::verify::contracts::refusal::end_wait;

use super::super::companion::{needs_contract_writer, track_contract_session};
use super::super::contract_budget::charge_orphaned_contract_writer;
use super::super::recovery::load_stage_at_path;
use super::super::Orchestrator;
use super::session_is_current_for_stage;

/// What a probe says about a session record, asked under the stage's admission
/// lock.
pub(in crate::orchestrator::core) enum RecordState {
    Alive,
    Dead,
    /// No process was found, but the launch may still start one.
    TooYoung,
    Unknown(anyhow::Error),
}

/// What became of a writer found dead.
enum DeadWriter {
    /// The stage no longer names it.
    Released,
    /// Its budget is spent: the stage has to wait for a human.
    BudgetSpent,
    /// The stage is as it was found.
    Kept,
}

/// Whether `session` is the contract writer `stage` names.
pub(in crate::orchestrator::core) fn session_is_current_writer(
    stage: &Stage,
    session: &Session,
) -> bool {
    session.session_type == SessionType::Contract
        && stage.unit_record.contract_session.as_deref() == Some(session.id.as_str())
        && session.stage_id.as_deref() == Some(stage.id.as_str())
}

/// Name an adopted agent in the slot of its kind when the stage is `Executing`
/// and the slot is empty. A stage that needs no contract writer takes none, and
/// `stage.session` takes the stage's worker kind alone.
pub(super) fn claim_empty_slot(stage: &mut Stage, session: &Session, work_dir: &Path) -> bool {
    let is_writer = session.session_type == SessionType::Contract;
    let fits = if is_writer {
        needs_contract_writer(stage, work_dir)
    } else {
        is_worker_session_type(stage, session.session_type)
    };
    if stage.status != StageStatus::Executing || !fits {
        return false;
    }
    let slot = if is_writer {
        &mut stage.unit_record.contract_session
    } else {
        &mut stage.session
    };
    if slot.is_some() {
        return false;
    }
    *slot = Some(session.id.clone());
    stage.updated_at = Utc::now();
    true
}

/// Charge the dead `writer` and clear its slot, inside the locked update. The
/// status and the stage session stay as they are, a wait for the operator
/// included: that wait is the stage session's.
fn release_dead_writer(
    stage: &mut Stage,
    writer: &Session,
    work_dir: &Path,
    manual_mode: bool,
) -> Result<DeadWriter> {
    if !matches!(
        stage.status,
        StageStatus::Queued
            | StageStatus::Executing
            | StageStatus::WaitingForInput
            | StageStatus::NeedsHandoff
            | StageStatus::Blocked
    ) {
        return Ok(DeadWriter::Kept);
    }
    // The charge applies to an `Executing` stage and may move the stage it is
    // given, so it gets a copy whose wait has ended.
    let mut charged = stage.clone();
    if charged.status == StageStatus::WaitingForInput {
        end_wait(&mut charged)?;
    }
    if charge_orphaned_contract_writer(&mut charged, writer, work_dir, manual_mode)? {
        // The review escalation acts on running stages only, so a requeued
        // stage takes its review here.
        if stage.status == StageStatus::Queued {
            *stage = charged;
        }
        return Ok(DeadWriter::BudgetSpent);
    }
    stage.unit_record.contract_session = None;
    stage.updated_at = Utc::now();
    Ok(DeadWriter::Released)
}

impl Orchestrator {
    /// The caller holds the admission lock of the session's stage.
    pub(in crate::orchestrator::core) fn judge_record(&self, session: &Session) -> RecordState {
        match self.liveness.is_alive(session) {
            Ok(true) => RecordState::Alive,
            Ok(false)
                if identityless_record_is_dead(
                    &self.config.work_dir,
                    session,
                    Admission::Held,
                    Utc::now(),
                ) =>
            {
                RecordState::Dead
            }
            Ok(false) => RecordState::TooYoung,
            Err(error) => RecordState::Unknown(error),
        }
    }

    /// The writer `stage` names when it froze nothing and is proven dead. The
    /// caller holds the stage's admission lock.
    pub(in crate::orchestrator::core) fn dead_unfrozen_writer(
        &self,
        stage: &Stage,
    ) -> Option<Session> {
        let work_dir = &self.config.work_dir;
        let writer_id = stage.unit_record.contract_session.as_deref()?;
        if !needs_contract_writer(stage, work_dir) {
            return None;
        }
        let writer = load_session_exact(work_dir, writer_id)
            .inspect_err(|error| {
                tracing::warn!(stage_id = %stage.id, session_id = %writer_id, %error,
                    "Cannot read the contract writer of a stage under recovery");
            })
            .ok()??;
        let dead = session_is_current_writer(stage, &writer)
            && matches!(self.judge_record(&writer), RecordState::Dead);
        dead.then_some(writer)
    }

    /// Drop what is left of a writer settled as dead: its heartbeat, which its
    /// replacement must not inherit, and its place in the map.
    pub(in crate::orchestrator::core) fn forget_dead_writer(
        &mut self,
        stage_id: &str,
        session_id: &str,
    ) {
        cleanup_contract_heartbeat(&self.config.work_dir, stage_id);
        self.monitor.forget_contract_heartbeat(stage_id);
        let tracked = self.contract_sessions.get(stage_id);
        if tracked.is_some_and(|tracked| tracked.id == session_id) {
            self.contract_sessions.remove(stage_id);
        }
    }

    /// Track the live writer `stage` names, or settle a dead one. Returns
    /// whether a dead one was settled.
    ///
    /// A writer that cannot be judged stays named and untracked, and
    /// `deferred_orphans` is not used: it holds the stage's own session.
    /// `writer_to_launch` tracks the writer or replaces it, uncharged, once the
    /// probe can tell.
    pub(in crate::orchestrator::core) fn recover_current_writer(
        &mut self,
        stage: &Stage,
        stage_path: &Path,
        writer: &Session,
    ) -> Result<bool> {
        let _admission = match lock_for_daemon(&self.config.work_dir, &stage.id) {
            Ok(guard) => guard,
            Err(error) => {
                tracing::warn!(stage_id = %stage.id, error = %format!("{error:#}"),
                    "Cannot take the admission lock during recovery; leaving the writer to the tick");
                return Ok(false);
            }
        };
        match self.judge_record(writer) {
            RecordState::Alive => {
                let settled = self.settled_live_session(writer);
                track_contract_session(self, &stage.id, settled);
                Ok(false)
            }
            RecordState::Dead => self.settle_dead_writer(stage_path, writer),
            RecordState::TooYoung => Ok(false),
            RecordState::Unknown(error) => {
                tracing::warn!(session_id = %writer.id, %error,
                    "Unknown contract writer liveness during recovery; leaving it named");
                Ok(false)
            }
        }
    }

    fn settle_dead_writer(&mut self, stage_path: &Path, writer: &Session) -> Result<bool> {
        let stage_id = writer.stage_id.as_deref().expect("current contract writer");
        let work_dir = self.config.work_dir.clone();
        let manual_mode = self.config.manual_mode;
        let mut outcome = DeadWriter::Kept;
        update_stage_at_path(stage_id, stage_path, &work_dir, |stage| {
            // The stage session's record may have been read first, and have
            // settled this writer with it.
            if !session_is_current_writer(stage, writer) {
                return Ok(());
            }
            match release_dead_writer(stage, writer, &work_dir, manual_mode) {
                Ok(settled) => outcome = settled,
                Err(error) => tracing::warn!(%stage_id, session_id = %writer.id,
                    error = %format!("{error:#}"),
                    "Cannot charge an orphaned contract session; leaving its stage as it is"),
            }
            Ok(())
        })?;
        match outcome {
            DeadWriter::Kept => return Ok(false),
            DeadWriter::Released => {}
            DeadWriter::BudgetSpent => {
                // One unreadable record must not stop the start of every stage:
                // the writer stays named, for the monitor to report again.
                if let Err(error) = self.review_spent_contract_budget(stage_id, stage_path, writer)
                {
                    tracing::warn!(%stage_id, session_id = %writer.id,
                        error = %format!("{error:#}"),
                        "Cannot send a stage with a spent contract budget to review; \
                         leaving it as it is");
                    return Ok(false);
                }
            }
        }
        self.forget_dead_writer(stage_id, &writer.id);
        self.discard_retired_session(&writer.id);
        tracing::warn!(%stage_id, session_id = %writer.id, "Recovered an orphaned contract writer");
        Ok(true)
    }

    /// End the stage session, unless it is dead too, and send the stage to
    /// human review. The scan may not have reached the stage session's record,
    /// and the escalation takes down only a tracked session.
    fn review_spent_contract_budget(
        &mut self,
        stage_id: &str,
        stage_path: &Path,
        writer: &Session,
    ) -> Result<()> {
        let stage = load_stage_at_path(stage_path)?;
        if let Some(session) = load_assigned_session(&self.config.work_dir, &stage)? {
            if session_is_current_for_stage(&stage, &session)
                && !matches!(self.judge_record(&session), RecordState::Dead)
            {
                self.active_sessions
                    .entry(stage_id.to_string())
                    .or_insert(session);
            }
        }
        self.escalate_contract_phase(stage_id, &writer.id)?;
        let status = load_stage_at_path(stage_path)?.status;
        self.graph.mark_status(stage_id, status)?;
        Ok(())
    }
}
