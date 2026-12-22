//! Silence measured for the contract writer in its own session slot.

use crate::verify::contracts::refusal::writer_wait;

use super::{
    host_job_holds_session, Detection, Handlers, HeartbeatWatcher, MonitorEvent, Session, Stage,
    HELD_LINE,
};

impl Detection {
    pub(super) fn writer_silence_event(
        &mut self,
        session: &Session,
        stage: &Stage,
        watcher: &HeartbeatWatcher,
        handlers: &Handlers,
    ) -> Option<MonitorEvent> {
        if stage.unit_record.contract_session.as_ref() != Some(&session.id) {
            return None;
        }
        let heartbeat = watcher
            .contract_heartbeat(&stage.id)
            .filter(|heartbeat| heartbeat.session_id == session.id);
        let since = heartbeat.map_or(session.created_at, |heartbeat| {
            heartbeat.effective_progress_at()
        });
        let now = watcher.now();
        let silence = now.signed_duration_since(since).num_seconds().max(0) as u64;
        let timeout = stage.effective_subagent_timeout_secs();
        if silence <= timeout {
            self.clear_hung_report(&session.id);
            return None;
        }
        let work_dir = handlers.work_dir();
        if writer_wait::waits(work_dir, &stage.id, &session.id) {
            return None;
        }
        // Sampled on every silent poll, so the command's CPU growth is seen.
        let foreground_held =
            self.foreground_command_holds(work_dir, session, heartbeat, timeout, now);
        let completion_line = (foreground_held
            || host_job_holds_session(work_dir, stage, &session.id, now))
        .then_some(HELD_LINE);
        if !self.hung_report_due(&session.id, silence, timeout, completion_line)
            || !matches!(handlers.check_session_alive(session), Ok(Some(true)))
        {
            return None;
        }
        self.record_hung_report(&session.id, silence, timeout, completion_line);
        Some(MonitorEvent::SessionHung {
            session_id: session.id.clone(),
            stage_id: Some(stage.id.clone()),
            stale_duration_secs: silence,
            timeout_secs: timeout,
            last_activity: heartbeat.and_then(|heartbeat| heartbeat.activity.clone()),
            finished_without_completing: false,
        })
    }
}
