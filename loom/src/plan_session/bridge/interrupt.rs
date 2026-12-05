//! Interrupt an active turn or an unconfirmed room delivery.
use std::sync::{atomic::Ordering, Arc};
use std::time::{Duration, Instant};

use super::{
    commands::Step,
    guard,
    session::{PasteControl, Phase, Session},
    Bridge, BridgeError,
};
use crate::plan_session::model::{Delivery, DenyReason, NoticeKind, SessionState};

/// How long the queue waits for the idle an Escape causes (px-state-04).
const QUIET: Duration = Duration::from_secs(5);
const INTERRUPTED: &str = "the user stopped this turn";

#[cfg(test)]
#[path = "tests_room_stop.rs"]
mod tests;

impl Bridge {
    /// Deny pending prompts, return queued input, and press Escape once.
    pub fn interrupt(&self, id: &str) -> Result<Vec<String>, BridgeError> {
        let stopped = self.with_session(id, |session, step| {
            let texts = session.interrupt(step)?;
            let cancelled = if step.rooms {
                session.stop_room_paste(step)
            } else {
                None
            };
            Ok((texts, cancelled))
        });
        let (texts, paste) = stopped.ok_or(BridgeError::NoSession)??;
        if let Some(paste) = paste {
            // A paste already inside the host call finishes before Stop returns.
            drop(guard(&paste.in_progress));
        }
        self.flush();
        Ok(texts)
    }
}

impl Session {
    fn stop_room_paste(&mut self, step: &mut Step) -> Option<Arc<PasteControl>> {
        let active = self.flow.delivery.delivering.take();
        let control = active.as_ref().map(|delivery| {
            delivery.control.cancelled.store(true, Ordering::Release);
            self.set_delivery(&delivery.item_ids, Delivery::Undelivered, step);
            delivery.control.clone()
        });
        let flow = &mut self.flow.delivery;
        flow.enter_due = None;
        flow.paused = false;
        let timed_out = std::mem::take(&mut flow.undelivered);
        for paste in timed_out.into_iter().chain(active) {
            if paste.reached_pane {
                self.remember_stopped_prompt(paste.match_text);
            }
        }
        control
    }

    pub(super) fn remember_stopped_prompt(&mut self, key: String) {
        let stopped = &mut self.flow.delivery.stopped_prompts;
        stopped.push_back(key);
        if stopped.len() > super::confirm::UNDELIVERED_KEPT {
            stopped.pop_front();
        }
    }

    /// Deny open requests and schedule one Escape. A room can also stop a paste
    /// whose submit has not been observed or whose delivery has timed out.
    pub(super) fn interrupt(&mut self, step: &mut Step) -> Result<Vec<String>, BridgeError> {
        let running = matches!(
            self.state(),
            SessionState::Working | SessionState::Permission
        );
        let unconfirmed = step.rooms
            && (self.flow.delivery.delivering.is_some()
                || self.flow.delivery.paused
                || self.flow.turn.slot_required);
        if (!running && !unconfirmed) || !matches!(self.phase, Phase::Live) {
            return Err(BridgeError::NotRunning);
        }
        self.deny_open(DenyReason::Interrupt, INTERRUPTED, step);
        let texts = self.return_unsent(step);
        if !self.flow.turn.pressed {
            self.flow.turn.pressed = true;
            self.flow.turn.press_pending = true;
            self.flow.delivery.quiet_until = Some(Instant::now() + QUIET);
            let text = if texts.is_empty() {
                "Stopped"
            } else {
                "Stopped; the queued messages went back to the tab that stopped"
            };
            self.notice(NoticeKind::Stopped, text, step);
        }
        Ok(texts)
    }
}
