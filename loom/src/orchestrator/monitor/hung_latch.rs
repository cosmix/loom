//! Latches stage silence warnings and escalation reports. A new heartbeat
//! clears both latches. A running host job holds escalation for the session
//! that relayed it until the job ends or passes its deadline.
//! Judges use [`super::judge_watchdog`] and their own heartbeat semantics.

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::host_verify::runner::job_deadline_secs;
use crate::host_verify::JobRecord;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::Stage;
use crate::native_worker::index::stage_disposition;

use super::config::MonitorConfig;
use super::detection::Detection;
use super::events::MonitorEvent;
use super::handlers::Handlers;
use super::heartbeat::{HeartbeatStatus, HeartbeatWatcher};
use super::never_worked::silence_without_heartbeat;
use super::parked::stage_looks_finished;
use super::stall_line::{is_stall_escalation, running_completion_line};

pub(crate) mod queue_hold;
mod writer;

pub(crate) use queue_hold::queue_holds_session;

impl Detection {
    /// Reports a running session's silence using its role's heartbeat and budget.
    pub(super) fn session_silence_event(
        &mut self,
        session: &Session,
        stages: &[Stage],
        heartbeat_watcher: &HeartbeatWatcher,
        config: &MonitorConfig,
        handlers: &Handlers,
    ) -> Option<MonitorEvent> {
        if session.status != SessionStatus::Running {
            return None;
        }
        let stage_id = session.stage_id.as_deref()?;

        let stage = stages.iter().find(|stage| stage.id == stage_id);
        if session.session_type == SessionType::Contract {
            return self.writer_silence_event(session, stage?, heartbeat_watcher, handlers);
        }

        // Resolve this stage's response budget for the shared watcher.
        let timeout_secs = stage
            .map(Stage::effective_subagent_timeout_secs)
            .unwrap_or_else(|| config.hung_timeout.as_secs());

        if session.session_type == SessionType::Adjudication {
            return self.adjudicator_stall_event(
                session,
                stage_id,
                stages,
                heartbeat_watcher,
                timeout_secs,
                handlers,
            );
        }
        self.stage_silence_event(
            session,
            stages,
            heartbeat_watcher,
            timeout_secs,
            handlers,
            &config.work_dir,
        )
    }

    /// A stage agent that has stopped heartbeating, or never started: the
    /// first silence past the budget is reported, then one more at the
    /// escalation line, which a running host job of the stage holds back.
    fn stage_silence_event(
        &mut self,
        session: &Session,
        stages: &[Stage],
        heartbeat_watcher: &HeartbeatWatcher,
        timeout_secs: u64,
        handlers: &Handlers,
        work_dir: &Path,
    ) -> Option<MonitorEvent> {
        let stage_id = session.stage_id.as_deref()?;
        let stale_duration_secs =
            self.stage_silence_secs(session, stage_id, heartbeat_watcher, timeout_secs)?;
        let stage = stages.iter().find(|stage| stage.id == stage_id);
        let completion_line =
            self.silence_completion_line(session, stage, heartbeat_watcher, timeout_secs, work_dir);
        // A dead PID is a crash, and crash detection in
        // `detect_session_changes` owns it, so only a live one is reported hung.
        if !self.hung_report_due(
            &session.id,
            stale_duration_secs,
            timeout_secs,
            completion_line,
        ) || !matches!(handlers.check_session_alive(session), Ok(Some(true)))
        {
            return None;
        }
        let event = hung_event(
            session,
            stage_id,
            stages,
            heartbeat_watcher,
            stale_duration_secs,
            timeout_secs,
        );
        self.record_hung_report(
            &session.id,
            stale_duration_secs,
            timeout_secs,
            completion_line,
        );
        Some(event)
    }

    fn silence_completion_line(
        &mut self,
        session: &Session,
        stage: Option<&Stage>,
        heartbeat_watcher: &HeartbeatWatcher,
        timeout_secs: u64,
        work_dir: &Path,
    ) -> Option<u64> {
        let held = stage.is_some_and(|stage| {
            host_job_holds_session(work_dir, stage, &session.id, heartbeat_watcher.now())
        });
        let stage_id = session.stage_id.as_deref()?;
        let heartbeat = heartbeat_watcher.heartbeat_of(stage_id, &session.id);
        let foreground_held = self.foreground_command_holds(
            work_dir,
            session,
            heartbeat,
            timeout_secs,
            heartbeat_watcher.now(),
        );
        let native_held = stage_disposition(work_dir, stage_id)
            .blocker(stage_id)
            .is_some();
        if held
            || foreground_held
            || native_held
            || queue_holds_session(work_dir, stage_id, heartbeat_watcher.now())
        {
            Some(HELD_LINE)
        } else {
            running_completion_line(heartbeat, &session.id, stage)
        }
    }

    /// Silence of a stage session, or `None` when it answers (resetting its latch).
    fn stage_silence_secs(
        &mut self,
        session: &Session,
        stage_id: &str,
        heartbeat_watcher: &HeartbeatWatcher,
        timeout_secs: u64,
    ) -> Option<u64> {
        // The session ID keeps a previous session's stale heartbeat from flagging this one.
        let status = heartbeat_watcher.check_session_hung(
            stage_id,
            &session.id,
            Duration::from_secs(timeout_secs),
        );
        match status {
            HeartbeatStatus::Hung {
                stale_duration_secs,
                ..
            } => Some(stale_duration_secs),
            // Answering again: the next silence starts from the first warning.
            HeartbeatStatus::Healthy => {
                self.clear_hung_report(&session.id);
                None
            }
            // Measured from spawn, so a session that never reaches a tool call is reported.
            HeartbeatStatus::NoHeartbeat => {
                silence_without_heartbeat(session, heartbeat_watcher.now(), timeout_secs)
            }
        }
    }

    /// Whether this silence is worth an event: the first one for the session,
    /// then one more when it crosses the escalation line.
    pub(super) fn hung_report_due(
        &self,
        session_id: &str,
        stale_duration_secs: u64,
        timeout_secs: u64,
        completion_line: Option<u64>,
    ) -> bool {
        if !self.reported_hung_sessions.contains(session_id) {
            return true;
        }
        is_stall_escalation(stale_duration_secs, timeout_secs, completion_line)
            && !self.escalated_hung_sessions.contains(session_id)
    }

    /// Record an emitted report so it is not repeated at every poll.
    pub(super) fn record_hung_report(
        &mut self,
        session_id: &str,
        stale_duration_secs: u64,
        timeout_secs: u64,
        completion_line: Option<u64>,
    ) {
        self.reported_hung_sessions.insert(session_id.to_string());
        if is_stall_escalation(stale_duration_secs, timeout_secs, completion_line) {
            self.escalated_hung_sessions.insert(session_id.to_string());
        }
    }

    /// Forget a session's reports. Called for a fresh heartbeat and for a
    /// healthy one: the session is answering again, so the next silence is a
    /// new episode that starts from the first warning.
    pub(super) fn clear_hung_report(&mut self, session_id: &str) {
        self.reported_hung_sessions.remove(session_id);
        self.escalated_hung_sessions.remove(session_id);
        self.foreground_commands_seen.remove(session_id);
    }

    /// Both latches, so a test can say which line a session has crossed.
    #[cfg(test)]
    pub(super) fn hung_latches(
        &self,
    ) -> (
        &std::collections::HashSet<String>,
        &std::collections::HashSet<String>,
    ) {
        (&self.reported_hung_sessions, &self.escalated_hung_sessions)
    }
}

/// The escalation line while a host job holds it: never reached, so the
/// warning is still due and the escalating report is not, nor latched.
const HELD_LINE: u64 = u64::MAX;

impl super::core::Monitor {
    /// A handler can observe fresh work after detection latched its report.
    /// Preserve warnings and measured progress; retry when the hold expires.
    pub(crate) fn defer_hung_escalation(&mut self, session_id: &str) {
        self.detection.escalated_hung_sessions.remove(session_id);
    }
}

/// Whether `stage`'s current host job holds the escalation of the stage's
/// active session ([`host_job_holds_session`]); a stage with none holds
/// nothing.
#[cfg(test)]
pub(crate) fn host_job_holds_escalation(
    work_dir: &Path,
    stage: &Stage,
    now: DateTime<Utc>,
) -> bool {
    stage
        .session
        .as_deref()
        .is_some_and(|session_id| host_job_holds_session(work_dir, stage, session_id, now))
}

/// Whether `stage`'s current host job holds the escalation of `session_id`:
/// that session relayed the job, which has not ended and is within its
/// deadline (`job_deadline_secs`) plus any time its commands waited for check
/// slots, counted from its start, or from its queueing while it waits to
/// start, so a job no runner ever starts cannot hold a session forever. Small
/// job files are read; a record that cannot be read holds nothing.
pub(crate) fn host_job_holds_session(
    work_dir: &Path,
    stage: &Stage,
    session_id: &str,
    now: DateTime<Utc>,
) -> bool {
    match crate::host_verify::store::load_current(work_dir, &stage.id) {
        Ok(Some(record)) if record.session_id == session_id => {
            let slot_wait = job_slot_wait(work_dir, &record, now);
            job_holds(&record, job_deadline_secs(stage), slot_wait, now)
        }
        Ok(Some(_)) => false,
        Ok(None) => false,
        Err(error) => {
            tracing::debug!(
                stage_id = %stage.id,
                error = %format!("{error:#}"),
                "cannot read the stage's host job; its sessions' stalls are not held",
            );
            false
        }
    }
}

fn job_slot_wait(work_dir: &Path, record: &JobRecord, now: DateTime<Utc>) -> Duration {
    if record.state.is_terminal() {
        return Duration::ZERO;
    }
    match crate::host_verify::slot_wait::load_slot_wait(
        work_dir,
        record.kind,
        &record.stage_id,
        &record.id,
    ) {
        Ok(Some(wait)) => wait.total(now),
        Ok(None) => Duration::ZERO,
        Err(error) => {
            tracing::debug!(
                stage_id = %record.stage_id,
                job_id = %record.id,
                error = %format!("{error:#}"),
                "cannot read the host job's slot wait; treating it as zero",
            );
            Duration::ZERO
        }
    }
}

fn job_holds(
    record: &JobRecord,
    deadline_secs: u64,
    slot_wait: Duration,
    now: DateTime<Utc>,
) -> bool {
    if record.state.is_terminal() {
        return false;
    }
    let since = record.started_at.unwrap_or(record.queued_at);
    let Ok(elapsed) = now.signed_duration_since(since).to_std() else {
        return true;
    };
    elapsed < Duration::from_secs(deadline_secs).saturating_add(slot_wait)
}

/// Build the `SessionHung` event for a session whose heartbeat has gone stale.
///
/// Kept out of the detection loop so the classification has somewhere to live,
/// and so the two git probes behind [`stage_looks_finished`] are visibly paid
/// once per hung REPORT rather than once per poll.
pub(super) fn hung_event(
    session: &Session,
    stage_id: &str,
    stages: &[Stage],
    heartbeat_watcher: &HeartbeatWatcher,
    stale_duration_secs: u64,
    timeout_secs: u64,
) -> MonitorEvent {
    // A previous session's activity must not describe this one.
    let last_activity = heartbeat_watcher
        .heartbeat_of(stage_id, &session.id)
        .and_then(|hb| hb.activity.clone());

    let finished_without_completing = stages
        .iter()
        .find(|s| s.id == stage_id)
        .is_some_and(|stage| stage_looks_finished(session, stage));

    MonitorEvent::SessionHung {
        session_id: session.id.clone(),
        stage_id: Some(stage_id.to_string()),
        stale_duration_secs,
        timeout_secs,
        last_activity,
        finished_without_completing,
    }
}

#[cfg(test)]
#[path = "hung_latch_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "hung_latch_hold_tests.rs"]
mod hold_tests;
