//! Turn reservations in rooms mode. Queue claims, cancellations and slot changes share the session lock.

use std::collections::{BTreeSet, VecDeque};

use super::commands::{Effect, Step};
use super::session::{Inner, Phase, Session};
use super::{Bridge, BridgeError, BridgeEvent};
use crate::plan_server::hosted::oplog::{emit, OpEvent};
use crate::plan_session::kind::SessionKind;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnSlots {
    pub cap: Option<u32>,
    pub running: Vec<String>,
    pub waiting: Vec<String>,
}

pub(super) struct RoomsMode {
    pub(super) turn_gate: TurnGate,
}

#[derive(Default)]
pub(super) struct TurnGate {
    turn_cap: u32,
    running: BTreeSet<String>,
    waiting: VecDeque<String>,
    /// A queued delivery whose session started a different turn while waiting.
    suspended: BTreeSet<String>,
}

impl TurnGate {
    fn try_take(&mut self, session: &str) -> bool {
        let first = self.waiting.front().is_none_or(|head| head == session);
        if first && self.running.len() < self.turn_cap as usize {
            self.waiting.pop_front();
            self.running.insert(session.to_owned());
            return true;
        }
        if !self.waiting.iter().any(|id| id == session) {
            self.waiting.push_back(session.to_owned());
        }
        false
    }

    pub(super) fn cancel_wait(&mut self, session: &str) {
        self.waiting.retain(|id| id != session);
        self.suspended.remove(session);
    }

    pub(super) fn remove(&mut self, session: &str) {
        self.running.remove(session);
        self.cancel_wait(session);
    }

    fn settle(&mut self, session: &Session) {
        if !matches!(session.phase, Phase::Live) {
            self.remove(&session.id);
            return;
        }
        let delivery = &session.flow.delivery;
        if session.flow.ending.plan.is_some()
            || (delivery.opening.is_none() && delivery.queue.is_empty())
        {
            self.cancel_wait(&session.id);
        }
        let in_flight = delivery
            .delivering
            .as_ref()
            .is_some_and(|d| d.sent_at.is_some() && !d.closing);
        // A late confirmation or a self-started turn is already running in Claude.
        // Count it even at capacity so no further paste can take a borrowed slot.
        let exempt = matches!(session.kind, SessionKind::Pressure { .. });
        if exempt || (!in_flight && !session.flow.turn.slot_required) {
            self.running.remove(&session.id);
            if self.suspended.remove(&session.id) {
                self.waiting.push_back(session.id.clone());
            }
        } else if !self.running.contains(&session.id) {
            self.running.insert(session.id.clone());
            if let Some(at) = self.waiting.iter().position(|id| id == &session.id) {
                self.waiting.remove(at);
                self.suspended.insert(session.id.clone());
            }
        }
    }
}

impl Session {
    pub(super) fn claim_slot(&self, gate: Option<&mut TurnGate>, step: &mut Step) -> bool {
        let Some(turn_gate) = gate else {
            return true;
        };
        if matches!(self.kind, SessionKind::Pressure { .. }) {
            return true;
        }
        let was_waiting = turn_gate.waiting.iter().any(|id| id == &self.id);
        let granted = turn_gate.try_take(&self.id);
        let waiting = !granted;
        if waiting != was_waiting {
            step.event(BridgeEvent::Waiting {
                session: self.id.clone(),
                waiting,
            });
        }
        granted
    }
}

impl Inner {
    pub(super) fn check_capacity(&self, kind: &SessionKind) -> Result<(), BridgeError> {
        if let Some(reason) = self
            .authoring_pause
            .filter(|_| *kind == SessionKind::Authoring)
        {
            return Err(BridgeError::Busy(reason));
        }
        let background = kind.is_background();
        if !background && self.rooms.is_some() {
            return Ok(());
        }
        let mut active = self.sessions.values().filter(|s| s.active());
        if active.any(|s| s.kind.is_background() == background) {
            let why = if background {
                "a background session is running"
            } else {
                "a chat is running"
            };
            return Err(BridgeError::Busy(why));
        }
        Ok(())
    }
}

impl Bridge {
    /// An opening waiting for its first paste can be withdrawn by detaching the
    /// session. Test and request teardown atomically with the driver's slot claim.
    pub(crate) fn withdraw_opening(&self, id: &str) -> Result<bool, BridgeError> {
        let detached = self.with_session(id, |session, _| {
            if session.flow.delivery.opening.is_none() {
                return Ok(false);
            }
            if !session.accepts_input() {
                return Err(BridgeError::NotRunning);
            }
            session.plan_end(super::EndMode::Teardown, super::EndCause::Caller, None);
            Ok(true)
        });
        self.flush();
        detached.unwrap_or(Err(BridgeError::NoSession))
    }

    pub fn enable_rooms(&self, turn_cap: u32) {
        if turn_cap == 0 {
            emit(&OpEvent::Warning {
                message: "plan.claude_turns is zero; using 1".into(),
            });
        }
        let mut inner = self.lock();
        let rooms = inner.rooms.get_or_insert_with(|| RoomsMode {
            turn_gate: TurnGate::default(),
        });
        rooms.turn_gate.turn_cap = turn_cap.max(1);
    }

    pub fn turn_slots(&self) -> TurnSlots {
        let inner = self.lock();
        let Some(rooms) = &inner.rooms else {
            return TurnSlots::default();
        };
        let gate = &rooms.turn_gate;
        TurnSlots {
            cap: Some(gate.turn_cap),
            running: gate.running.iter().cloned().collect(),
            waiting: gate.waiting.iter().cloned().collect(),
        }
    }

    pub(super) fn with_gate<R>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Session, &mut Step, Option<&mut TurnGate>) -> R,
    ) -> Option<(R, Option<String>)> {
        let (result, effects) = {
            let mut lock = self.lock();
            let inner = &mut *lock;
            let session = inner.sessions.get_mut(id)?;
            let rooms = inner.rooms.is_some();
            let chat = if rooms {
                !session.kind.is_background()
            } else {
                inner.chat.as_deref() == Some(id)
            };
            let mut step = Step::new(chat, rooms, self.config.standing_host_grants);
            let mut gate = inner.rooms.as_mut().map(|rooms| &mut rooms.turn_gate);
            let result = f(session, &mut step, gate.as_deref_mut());
            session.settle(&mut step);
            if let Some(gate) = gate {
                gate.settle(session);
            }
            inner.outbox.append(&mut step.out);
            let ends = step.effects.iter();
            inner.pins_ending += ends.filter(|e| matches!(e, Effect::EndPins { .. })).count();
            (result, step.effects)
        };
        Some((result, self.run_effects(id, effects)))
    }
}
