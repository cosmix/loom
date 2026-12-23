//! Current-attempt foreground evidence checked before a stall takedown.

use chrono::{DateTime, Utc};

use crate::models::session::Session;
use crate::native_worker::index::stage_disposition;
use crate::orchestrator::monitor::heartbeat::Heartbeat;
use crate::orchestrator::monitor::hung_latch::queue_holds_session;
use crate::orchestrator::monitor::never_worked::never_worked;
use crate::subagent_lifecycle::claude_running::{claude_start_running, unpaired_start_bound};
use crate::subagent_lifecycle::store::replay;

use super::super::super::Orchestrator;
use super::HungReport;

impl Orchestrator {
    /// A running start of this session's subagents holds the kill. The start
    /// ledger decides it, so a stale or idle journal record neither hides nor
    /// prolongs a hold; an unreadable journal holds nothing. A unit
    /// queue that moves without the session holds it too.
    pub(in crate::orchestrator::core::event_handler) fn foreground_stall_facts(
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
        let held = foreground_held
            || native_held
            || self.subagent_running(stage_id, report.session_id, now)
            || queue_holds_session(&self.config.work_dir, stage_id, now);
        (never_started, held)
    }

    pub(super) fn subagent_running(
        &self,
        stage_id: &str,
        session_id: &str,
        now: DateTime<Utc>,
    ) -> bool {
        let work_dir = &self.config.work_dir;
        replay(work_dir).is_ok_and(|index| {
            claude_start_running(
                &index,
                work_dir,
                stage_id,
                session_id,
                now,
                unpaired_start_bound(work_dir, stage_id),
            )
        })
    }
}
