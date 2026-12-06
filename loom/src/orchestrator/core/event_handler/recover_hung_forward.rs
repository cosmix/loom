//! Current-attempt foreground evidence checked before a stall takedown.

use chrono::{DateTime, Utc};

use crate::models::session::Session;
use crate::native_worker::index::stage_disposition;
use crate::orchestrator::monitor::heartbeat::Heartbeat;
use crate::orchestrator::monitor::never_worked::never_worked;

use super::super::super::Orchestrator;
use super::HungReport;

impl Orchestrator {
    pub(super) fn foreground_stall_facts(
        &mut self,
        stage_id: &str,
        session: Option<&Session>,
        heartbeat: Option<&Heartbeat>,
        report: &HungReport<'_>,
        now: DateTime<Utc>,
    ) -> (bool, bool) {
        let foreground_held = session.is_some_and(|session| {
            self.monitor
                .foreground_command_holds(session, heartbeat, report.timeout_secs)
        });
        let never_started = session.is_some_and(|session| {
            !self.monitor.observed_foreground_command(&session.id)
                && never_worked(session, heartbeat, now, report.timeout_secs)
        });
        let native_held = stage_disposition(&self.config.work_dir, stage_id)
            .blocker(stage_id)
            .is_some();
        (never_started, foreground_held || native_held)
    }
}
