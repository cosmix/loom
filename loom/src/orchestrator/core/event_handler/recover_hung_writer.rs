//! Warn about session silence and retire a stalled contract writer on its own.

use anyhow::Result;
use chrono::Utc;

use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};
use crate::orchestrator::monitor::heartbeat::{contract_heartbeat_path, read_heartbeat};
use crate::orchestrator::monitor::never_worked::is_escalation;
use crate::orchestrator::monitor::parked::hung_warning;
use crate::verify::contracts::refusal::writer_wait;

use super::{HungReport, Orchestrator, Stage};

pub(super) fn print_hung_warning(report: &HungReport<'_>, completion_line: Option<u64>) {
    eprintln!(
        "{}",
        hung_warning(
            report.session_id,
            report.stage_id,
            report.stale_duration_secs,
            report.timeout_secs,
            report.last_activity,
            report.finished_without_completing,
            completion_line,
        )
    );
}

impl Orchestrator {
    pub(super) fn recover_hung_writer(
        &mut self,
        stage: &Stage,
        report: &HungReport<'_>,
    ) -> Result<()> {
        if !is_escalation(report.stale_duration_secs, report.timeout_secs, false, None) {
            return Ok(());
        }
        let session_id = report.session_id;
        let writer = self.hung_session(session_id).filter(|session| {
            session.session_type == SessionType::Contract
                && session.status == SessionStatus::Running
                && session.stage_id.as_deref() == Some(stage.id.as_str())
        });
        let Some(writer) = writer.filter(|writer| !self.writer_held(stage, writer, report)) else {
            self.monitor.defer_hung_escalation(session_id);
            return Ok(());
        };

        // The terminal record drives ContractSessionEnded and its replacement budget.
        // Keep the stage's jobs and the writer's tracked handle until then.
        let result = self.kill_agents(&stage.id, vec![writer], SessionExitReason::Stalled);
        if !matches!(&result, Ok(survivors) if survivors.is_empty()) {
            self.monitor.defer_hung_escalation(session_id);
        }
        let survivors = result?;
        if !survivors.is_empty() {
            eprintln!(
                "Contract writer(s) {} of stage '{}' survived the stall takedown; retrying on the next poll.",
                survivors.join(", "),
                stage.id
            );
        }
        Ok(())
    }

    /// Evidence that the writer is still at work, rechecked before the kill.
    fn writer_held(&mut self, stage: &Stage, writer: &Session, report: &HungReport<'_>) -> bool {
        let work_dir = &self.config.work_dir;
        let heartbeat = read_heartbeat(&contract_heartbeat_path(work_dir, &stage.id)).ok();
        self.monitor
            .foreground_command_holds(writer, heartbeat.as_ref(), report.timeout_secs)
            || self.escalation_held(Some(stage), &writer.id)
            || self.subagent_running(&stage.id, &writer.id, Utc::now())
            || writer_wait::waits(&self.config.work_dir, &stage.id, &writer.id)
    }
}

#[cfg(test)]
#[path = "recover_hung_writer_tests.rs"]
mod tests;
