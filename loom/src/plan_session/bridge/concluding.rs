//! The last step of every end: publish `Ended`, drop or keep the session, and end the pins of
//! a turn that was still open.

use std::path::PathBuf;

use super::commands::Step;
use super::session::{Inner, Phase, ENDED_KEPT};
use super::{Bridge, BridgeEvent, EndOutcome};
use crate::plan_session::model::SessionState;
use crate::plan_session::state::Input;

impl Bridge {
    /// Publish `Ended`, move an ended chat to `previous`; `keep` leaves the session listed in
    /// that phase, `None` drops it. The pins of an open turn are ended after the lock, before
    /// the events go out: without that, the text store keeps the turn open and never marks
    /// the files it shares with an overlapping turn.
    pub(super) fn conclude(&self, id: &str, outcome: EndOutcome, keep: Option<Phase>) {
        let open_turn = {
            let mut inner = self.lock();
            self.conclude_locked(&mut inner, id, outcome, keep)
        };
        let Some(open_turn) = open_turn else {
            return;
        };
        if let Some(turn) = open_turn {
            if let Some(pins) = &self.pins {
                pins.end_turn(&format!("{id}/{turn}"));
            }
            self.lock().pins_ending -= 1;
        }
        self.flush();
    }

    /// `None` without such a session; the inner value is the turn that was still open,
    /// already counted in `pins_ending`.
    fn conclude_locked(
        &self,
        inner: &mut Inner,
        id: &str,
        outcome: EndOutcome,
        keep: Option<Phase>,
    ) -> Option<Option<String>> {
        let chat = inner.chat.as_deref() == Some(id);
        let rooms = inner.rooms.is_some();
        if let Some(mode) = &mut inner.rooms {
            mode.turn_gate.remove(id);
        }
        let session = inner.sessions.get_mut(id)?;
        let published = chat || rooms && !session.kind.is_background();
        let mut step = Step::new(published, rooms, self.config.standing_host_grants);
        if !matches!(
            session.machine.state(),
            SessionState::Ended | SessionState::Failed
        ) {
            session.machine.apply(Input::EndRequested);
            session.machine.apply(Input::ProcessGone);
        }
        session.sync(&mut step);
        let open_turn = session.flow.turn.id.take();
        let ended = chat.then(|| session.ended_chat());
        let transcript = session.transcript.clone();
        let kind = session.kind.clone();
        let cause = session.flow.ending.plan.as_ref().map(|plan| plan.cause);
        step.event(BridgeEvent::Ended {
            id: id.to_owned(),
            kind,
            outcome,
            cause,
        });
        match keep {
            Some(phase) => session.phase = phase,
            None => {
                inner.sessions.remove(id);
            }
        }
        if chat {
            inner.previous = ended;
            inner.chat = None;
        }
        inner.remember_ended(id, transcript);
        inner.pins_ending += usize::from(open_turn.is_some());
        inner.outbox.append(&mut step.out);
        Some(open_turn)
    }
}

impl Inner {
    /// Keep the transcript of the last `ENDED_KEPT` ended sessions.
    fn remember_ended(&mut self, id: &str, transcript: Option<PathBuf>) {
        self.ended.push_back((id.to_owned(), transcript));
        if self.ended.len() > ENDED_KEPT {
            self.ended.pop_front();
        }
    }
}
