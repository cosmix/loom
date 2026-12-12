//! The no-progress bound of a Claude step's wait. Progress is any bridge event of the step's
//! session, or a newer write to one of its transcripts; the clock stands still while the
//! session waits for a person's answer.

use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use super::{RunEnv, Waited, ENDED_EARLY, TICK};
use crate::claude::idle::{describe, newest_mtime, IdleClock, MtimeWatch};
use crate::plan_server::pressure::driver::PressureSessions;
use crate::plan_session::bridge::BridgeEvent;
use crate::plan_session::model::SessionState;

/// What one wait knows about its session's progress.
pub(super) struct StepWatch {
    clock: IdleClock,
    transcripts: MtimeWatch,
}

impl StepWatch {
    pub(super) fn new(limit: Duration, now: Instant) -> Self {
        StepWatch {
            clock: IdleClock::new(limit, now),
            transcripts: MtimeWatch::new(),
        }
    }

    /// Count `event` when it is one of session `id`.
    fn observe(&mut self, event: &BridgeEvent, id: &str, now: Instant) {
        if session_of(event) != id {
            return;
        }
        self.clock.progress(now);
        match event {
            BridgeEvent::Waiting { waiting: true, .. } => self.clock.pause(),
            BridgeEvent::Waiting { waiting: false, .. } => self.clock.resume(now),
            // Pressure sessions are turn-gate exempt and never get `Waiting`; this arm is their pause.
            BridgeEvent::State {
                state: SessionState::Permission,
                ..
            } => self.clock.pause(),
            BridgeEvent::State { .. } => self.clock.resume(now),
            _ => {}
        }
    }

    /// Count a newer write to the session's transcript or one of its subagents'.
    pub(super) fn feed_transcripts(
        &mut self,
        sessions: &dyn PressureSessions,
        id: &str,
        now: Instant,
    ) {
        let Some(found) = sessions.transcripts(id) else {
            return;
        };
        let subagents = found.subagents.iter().map(|(_, path)| path);
        let paths = found.main.iter().chain(subagents).map(PathBuf::as_path);
        if self.transcripts.advanced(newest_mtime(paths)) {
            self.clock.progress(now);
        }
    }

    /// The idle time once the bound has expired.
    fn stalled(&self, now: Instant) -> Option<Duration> {
        self.clock.expired(now).then(|| self.clock.idle(now))
    }

    /// [`Self::stalled`] after one more look at the transcripts, which the wait reads less
    /// often than a short bound expires.
    pub(super) fn expired(
        &mut self,
        sessions: &dyn PressureSessions,
        id: &str,
        now: Instant,
    ) -> Option<Duration> {
        self.stalled(now)?;
        self.feed_transcripts(sessions, id, now);
        self.stalled(now)
    }
}

impl RunEnv {
    /// Wait one tick for events, count all that are queued, and report the end of session `id`.
    pub(super) fn next_end(&self, id: &str, watch: &mut StepWatch) -> Option<Waited> {
        let first = match self.events.recv_timeout(TICK) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => return None,
            Err(RecvTimeoutError::Disconnected) => {
                return Some(Waited::Ended(ENDED_EARLY.to_owned()));
            }
        };
        for event in std::iter::once(first).chain(self.events.try_iter()) {
            watch.observe(&event, id, Instant::now());
            match event {
                BridgeEvent::Ended {
                    id: ended, outcome, ..
                } if ended == id => return Some(self.step_ended(outcome)),
                _ => {}
            }
        }
        None
    }
}

/// Why a stalled step failed.
pub(super) fn stall_reason(idle: Duration) -> String {
    format!(
        "the session made no progress for {} (pressure.step_timeout_secs); it was stopped",
        describe(idle)
    )
}

fn session_of(event: &BridgeEvent) -> &str {
    match event {
        BridgeEvent::Waiting { session, .. } => session,
        BridgeEvent::Started { id, .. }
        | BridgeEvent::State { id, .. }
        | BridgeEvent::TurnStarted { id, .. }
        | BridgeEvent::TurnEnded { id, .. }
        | BridgeEvent::SubagentStopped { id, .. }
        | BridgeEvent::Background { id, .. }
        | BridgeEvent::Team { id, .. }
        | BridgeEvent::InputReturned { id, .. }
        | BridgeEvent::Ended { id, .. } => id,
    }
}
