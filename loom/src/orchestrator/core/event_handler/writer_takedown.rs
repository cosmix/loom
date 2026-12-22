//! Taking down the named contract writer while the stage session keeps working.

use anyhow::{ensure, Context, Result};

use crate::fs::session_files::load_session_exact;
use crate::fs::stage_admission::lock_for_daemon;
use crate::models::session::{SessionExitReason, SessionType};
use crate::models::stage::Stage;
use crate::orchestrator::core::companion::retire_contract_session;

use super::{clear_status_line, Orchestrator};

impl Orchestrator {
    /// Take down only the named writer, leaving the stage's jobs running.
    /// Return its id if it survived so the caller can defer releasing its slot.
    pub(super) fn take_down_writer(
        &mut self,
        stage_id: &str,
        reason: SessionExitReason,
    ) -> Result<Vec<String>> {
        let stage = self.load_stage(stage_id)?;
        let Some(writer_id) = stage.unit_record.contract_session.as_deref() else {
            return Ok(Vec::new());
        };
        let writer = load_session_exact(&self.config.work_dir, writer_id)?.with_context(|| {
            format!("stage '{stage_id}' names writer '{writer_id}' without a session record")
        })?;
        ensure!(
            writer.session_type == SessionType::Contract
                && writer.stage_id.as_deref() == Some(stage_id)
                && stage.session.as_deref() != Some(writer_id),
            "session '{writer_id}' is not a companion writer of stage '{stage_id}'"
        );
        let survivors = self.kill_agents(stage_id, vec![writer], reason)?;
        if survivors.is_empty() {
            self.contract_sessions.remove(stage_id);
        }
        Ok(survivors)
    }

    /// A park ends both agents. Returns whether no writer of `stage_id` is left
    /// running. A takedown that fails is reported and does not hold up the
    /// park: the stage session is already down.
    pub(super) fn end_parked_writer(&mut self, stage_id: &str) -> bool {
        let detail = match self.take_down_writer(stage_id, SessionExitReason::CriteriaBlocked) {
            Ok(survivors) if survivors.is_empty() => return true,
            Ok(survivors) => format!("still alive: {}", survivors.join(", ")),
            Err(error) => format!("{error:#}"),
        };
        clear_status_line();
        eprintln!(
            "Warning: The contract writer of parked stage '{stage_id}' may still be running \
             ({detail}). Exit that session before approving the review."
        );
        false
    }

    /// Handle a ceiling event for the named writer. The next tick launches its
    /// continuation through the uncharged missing-writer path.
    pub(super) fn hand_off_writer(&mut self, stage_id: &str, session_id: &str) -> Result<bool> {
        let names_writer =
            |stage: Stage| stage.unit_record.contract_session.as_deref() == Some(session_id);
        if !names_writer(self.load_stage(stage_id)?) {
            return Ok(false);
        }
        // Keep reset and launch out between checking the named writer and
        // dropping its slot after the kill.
        let _admission = lock_for_daemon(&self.config.work_dir, stage_id)?;
        if !names_writer(self.load_stage(stage_id)?) {
            return Ok(false);
        }
        let survivors = self.take_down_writer(stage_id, SessionExitReason::ContextCeiling)?;
        if survivors.is_empty() {
            retire_contract_session(self, stage_id)?;
        } else {
            clear_status_line();
            eprintln!(
                "Contract writer '{}' for stage '{stage_id}' survived ceiling takedown. Retrying next poll.",
                survivors.join(", ")
            );
        }
        Ok(true)
    }
}
