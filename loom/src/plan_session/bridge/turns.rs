//! The turns a prompt opens and a Stop closes: their pins, `TurnStarted` and `TurnEnded`, and
//! the files each turn changed.

use chrono::{DateTime, Utc};

use super::commands::{Effect, Step};
use super::session::Session;
use super::Bridge;
use super::BridgeEvent;
use crate::plan_session::model::{ChangedFile, ChatDelta};
use crate::plan_session::state::Input;

impl Session {
    pub(super) fn on_prompt(&mut self, at: DateTime<Utc>, prompt: Option<&str>, step: &mut Step) {
        self.confirm_prompt(prompt, step);
        let adopt = self.flow.turn.confirmed.is_none();
        // An unprompted turn may already be open from this prompt's transcript.
        if self.flow.turn.id.is_none() || self.flow.turn.prompted || !adopt {
            self.begin_turn(at, step);
        }
        self.flow.turn.prompted = true;
    }

    /// A transcript can confirm the paste before its hook or first assistant record.
    pub(super) fn open_confirmed_record(&mut self, line: &str, step: &mut Step) {
        if self.flow.turn.confirmed.is_none() {
            return;
        }
        let stamp = super::registry::stamp_of(line);
        if let Some(at) = stamp {
            if !self.after_idle(at) {
                self.flow.turn.confirmed = None;
                return;
            }
            self.machine.apply(Input::Record { at, main: true });
        }
        self.begin_turn(stamp.unwrap_or_else(Utc::now), step);
        self.flow.turn.prompted = false;
    }

    pub(super) fn after_idle(&self, at: DateTime<Utc>) -> bool {
        self.machine.last_idle_at().is_none_or(|idle| at > idle)
    }

    /// A turn Claude Code started without a prompt opens through the prompt path (px-state-08).
    pub(super) fn begin_unprompted(&mut self, fresh: bool, at: DateTime<Utc>, step: &mut Step) {
        if fresh && self.flow.turn.id.is_none() {
            self.begin_turn(at, step);
            self.flow.turn.prompted = false;
        }
    }

    /// Open (or adopt) a turn, pin it, announce it.
    pub(super) fn begin_turn(&mut self, at: DateTime<Utc>, step: &mut Step) {
        if self.flow.turn.id.is_some() {
            self.end_turn_at(Some(at), step);
        }
        let (turn, deltas) = self.mapper.begin_turn(at);
        self.emit(deltas, step);
        self.flow.turn.pressed = false;
        self.flow.ending.closing_stopped = false;
        self.flow.ending.stopped_turn = None;
        step.effects.push(Effect::BeginPins { turn: turn.clone() });
        let (id, turn_id) = (self.id.clone(), turn.clone());
        let delivery = self.flow.turn.confirmed.take();
        self.flow.turn.slot_required = !std::mem::take(&mut self.flow.turn.confirmed_closing);
        step.event(BridgeEvent::TurnStarted {
            id,
            turn_id,
            delivery,
        });
        self.flow.turn.id = Some(turn);
    }

    /// Close the mapper's open turn; a started turn also gets its pins ended and, after them,
    /// `finish_turn`. A turn already ended is not ended again (px-state-03).
    pub(super) fn end_turn(&mut self, step: &mut Step) {
        self.end_turn_at(None, step);
    }

    /// `end_turn` with the time of the evidence that ended the turn: the mapper still places
    /// a transcript record stamped before it in this turn when it is read later.
    pub(super) fn end_turn_at(&mut self, at: Option<DateTime<Utc>>, step: &mut Step) {
        self.flow.turn.slot_required = false;
        let deltas = self.mapper.end_turn(at);
        self.emit(deltas, step);
        if let Some(turn) = self.flow.turn.id.take() {
            step.effects.push(Effect::EndPins { turn });
        }
        self.flow.turn.pressed = false;
    }

    /// Merge the pins' changes with the tool-reported paths; publish them and `TurnEnded`.
    pub(super) fn finish_turn(
        &mut self,
        turn: &str,
        pinned: Vec<(String, Option<String>)>,
        step: &mut Step,
    ) {
        let by_tool = self.mapper.changed_by_tool(turn);
        let mut changed: Vec<ChangedFile> = pinned
            .into_iter()
            .map(|(path, before_hash)| ChangedFile {
                by_tool: by_tool.contains(&path),
                path,
                before_hash,
            })
            .collect();
        for path in by_tool {
            if !changed.iter().any(|file| file.path == path) {
                let (before_hash, by_tool) = (None, true);
                changed.push(ChangedFile {
                    path,
                    before_hash,
                    by_tool,
                });
            }
        }
        changed.sort_by(|a, b| a.path.cmp(&b.path));
        self.flow
            .turn
            .changed
            .insert(turn.to_owned(), changed.clone());
        if let Some(found) = self.mapper.turns().iter().find(|found| found.id == turn) {
            let delta = ChatDelta::TurnUpdated {
                turn_id: found.id.clone(),
                duration_ms: found.duration_ms,
                open: found.open,
                tokens: found.tokens,
                changed_files: changed.clone(),
                summaries_rebuilding: found.summaries_rebuilding.clone(),
            };
            self.emit(vec![delta], step);
        }
        let (id, turn_id) = (self.id.clone(), turn.to_owned());
        step.event(BridgeEvent::TurnEnded {
            id,
            turn_id,
            changed,
        });
    }
}

impl Bridge {
    /// A turn ended and its pins are still being ended: its session may already read as idle,
    /// but what the turn changed is not recorded yet.
    pub fn turn_ending(&self) -> bool {
        self.lock().pins_ending > 0
    }

    /// A chat session (`Authoring` or `Pressure`) has a turn open whatever its state, Ending
    /// included, or a turn's pins are still being ended. Both are read under one lock: a turn
    /// leaves `flow.turn.id` in the same step that counts it in `pins_ending`.
    pub fn chat_turn_open(&self) -> bool {
        let inner = self.lock();
        inner.pins_ending > 0
            || inner
                .sessions
                .values()
                .any(|session| !session.kind.is_background() && session.flow.turn.id.is_some())
    }
}
