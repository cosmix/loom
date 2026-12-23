//! Prompt answers: the journal events of each answer, superseded answers and
//! the held answer, and the rules that end the run on the newest answer.

use serde_json::Value;

use super::super::machine::HANDOFF_REPORT_HEADER;
use super::super::model::{NativeEvent, Outcome};
use super::close::{expire, Handoff};
use super::prompts::{Held, Slot, SlotKind};
use super::report::{PromptText, Report};
use super::{wire, AcpMachine, Action, Decision, RpcError};
use crate::units::throttle::classify_text;

impl AcpMachine {
    /// The answer to prompt request `id`; an id with no slot is ignored.
    pub(super) fn on_prompt_answer(
        &mut self,
        id: u64,
        result: Result<Value, RpcError>,
    ) -> Vec<Action> {
        let Some(index) = self.slots.iter().position(|slot| slot.rpc_id == id) else {
            return Vec::new();
        };
        let slot = self.slots.remove(index);
        // Every remaining slot after `index` is newer; with a stored decision
        // the newest already answered.
        let newest = index == self.slots.len() && self.decision.is_none();
        let mut actions = match result {
            Ok(value) => self.on_prompt_ok(slot, index, newest, &value),
            Err(error) => self.on_prompt_err(slot, newest, &error),
        };
        actions.extend(self.apply_stored_decision());
        actions
    }

    fn on_prompt_ok(
        &mut self,
        slot: Slot,
        index: usize,
        newest: bool,
        value: &Value,
    ) -> Vec<Action> {
        let stop = wire::stop_reason(value);
        let status = if newest {
            stop.clone()
        } else {
            "superseded".into()
        };
        let mut actions = self.completion_events(&slot, status, value);
        if slot.kind == SlotKind::NextTurn {
            actions.extend(self.messages.delivered_for_turn(&slot.turn_id));
        }
        if !newest {
            // The pre-empting prompt reached agy: its steer is delivered.
            if let Some(SlotKind::Steer { message_id }) = self.slots.get(index).map(|s| &s.kind) {
                let message_id = message_id.clone();
                actions.extend(self.messages.steer_result(&message_id, Ok(())));
            }
            // A steer whose own prompt answered reached agy whatever the order.
            if let SlotKind::Steer { message_id } = &slot.kind {
                actions.extend(self.messages.steer_result(message_id, Ok(())));
            }
            self.held = Some(Held {
                kind: slot.kind,
                stop,
                text: slot.text,
            });
            return actions;
        }
        if let SlotKind::Steer { message_id } = &slot.kind {
            actions.extend(self.messages.steer_result(message_id, Ok(())));
        }
        self.held = None;
        actions.extend(self.conclude(&slot.kind, &stop, &slot.text, None));
        actions
    }

    /// `TurnCompleted`, then a `Usage` for what the answer's usage adds to the
    /// snapshots already journaled for the turn (all of it when there were none).
    fn completion_events(&self, slot: &Slot, status: String, value: &Value) -> Vec<Action> {
        let mut actions = vec![Action::Persist(NativeEvent::TurnCompleted {
            turn_id: slot.turn_id.clone(),
            status,
        })];
        // NS7: per-call figures of the worker's own session replace the answer's total.
        if let Some(usage) =
            wire::usage(value).filter(|_| !self.children.own_calls_counted(&slot.turn_id))
        {
            let remainder = usage.minus(slot.usage);
            if !remainder.is_zero() || slot.usage.is_zero() {
                let (model, effort) = (self.config.model.clone(), self.config.effort.clone());
                actions.push(usage_action(&slot.turn_id, model, effort, remainder));
            }
        }
        actions
    }

    fn on_prompt_err(&mut self, slot: Slot, newest: bool, error: &RpcError) -> Vec<Action> {
        match slot.kind {
            SlotKind::Steer { message_id } => self.steer_refused(&message_id, newest, error),
            _ if !newest => Vec::new(),
            SlotKind::Handoff => {
                self.decide(expire(format_args!("turn refused: {}", error.message)))
            }
            SlotKind::Task | SlotKind::NextTurn
                if self.closed.is_some() && self.handoff == Handoff::AwaitCancelled =>
            {
                // The cancelled prompt answered with an error: the interrupted
                // turn is over either way, so the hand-off follows, after any
                // older prompt (as in `conclude`).
                if self.slots.is_empty() {
                    self.begin_handoff()
                } else {
                    Vec::new()
                }
            }
            SlotKind::Task | SlotKind::NextTurn => self.prompt_failed(error),
        }
    }

    /// A steer prompt answered with an error. When it was the newest and no
    /// other prompt is outstanding, the held answer (if any) ends the run.
    fn steer_refused(&mut self, message_id: &str, newest: bool, error: &RpcError) -> Vec<Action> {
        let mut actions = self
            .messages
            .steer_result(message_id, Err(error.message.clone()));
        // No state change means an older answer already delivered it.
        let delivered = actions.is_empty();
        if !newest || !self.slots.is_empty() {
            return actions;
        }
        match self.held.take() {
            Some(held) => {
                let refusal = delivered.then_some(error.message.as_str());
                actions.extend(self.conclude(&held.kind, &held.stop, &held.text, refusal));
            }
            None if self.closed.is_some() && self.handoff == Handoff::AwaitCancelled => {
                // The cancelled steer prompt answered with an error: the
                // interrupted turn is over, so the hand-off follows.
                actions.extend(self.begin_handoff());
            }
            None => {
                actions.extend(self.prompt_failed(error));
            }
        }
        actions
    }

    /// Ends the run on a prompt error. A throttle named by the error's code or
    /// message is persisted first, so the journal holds it before the end.
    fn prompt_failed(&mut self, error: &RpcError) -> Vec<Action> {
        let mut actions: Vec<Action> = prompt_throttle(error).into_iter().collect();
        let reason = format!("session/prompt failed: {}", error.message);
        let decision = self.end_decision(Outcome::Failed, reason);
        actions.extend(self.decide(decision));
        actions
    }

    /// The rules for the newest answer: a prompt of `kind` stopped with `stop`
    /// and wrote `text`. `refusal` names a delivered steer whose prompt was
    /// refused after the held answer.
    fn conclude(
        &mut self,
        kind: &SlotKind,
        stop: &str,
        text: &PromptText,
        refusal: Option<&str>,
    ) -> Vec<Action> {
        if *kind == SlotKind::Handoff {
            return self.decide(handoff_decision(stop, text));
        }
        if let Some(closed) = &self.closed {
            if self.handoff == Handoff::AwaitCancelled {
                // An older prompt still outstanding would be pre-empted by the
                // hand-off and its answer blurred; its own answer (or the
                // grace already armed) moves the run on.
                if !self.slots.is_empty() {
                    return Vec::new();
                }
                return self.begin_handoff();
            }
            let decision = Decision::plain(closed.outcome, closed.reason.clone());
            return self.decide(decision);
        }
        match stop {
            "end_turn" if self.messages.has_queued() => self.send_next_turn(),
            "end_turn" => self.decide(succeeded(text, refusal)),
            "cancelled" => self.decide(Decision::plain(Outcome::Cancelled, "prompt cancelled")),
            other => self.decide(Decision::plain(
                Outcome::Failed,
                format!("prompt ended {other}"),
            )),
        }
    }

    /// Finishes now, or, while older prompts are outstanding, stores the
    /// decision and arms the grace that bounds the wait for them.
    pub(super) fn decide(&mut self, decision: Decision) -> Vec<Action> {
        if self.slots.is_empty() {
            return self.finish_with(decision);
        }
        self.decision = Some(decision);
        vec![Action::ArmGrace]
    }

    /// Finishes with the stored decision once no older prompt is outstanding.
    fn apply_stored_decision(&mut self) -> Vec<Action> {
        if !self.slots.is_empty() {
            return Vec::new();
        }
        match self.decision.take() {
            Some(decision) => self.finish_with(decision),
            None => Vec::new(),
        }
    }
}

/// A `Usage` journal event of `usage` for `turn_id`.
pub(super) fn usage_action(
    turn_id: &str,
    model: String,
    effort: String,
    usage: wire::PromptUsage,
) -> Action {
    Action::Persist(NativeEvent::Usage {
        turn_id: turn_id.to_owned(),
        model,
        effort,
        input: usage.input,
        cache_read: usage.cache_read,
        cache_write: usage.cache_write,
        output: usage.output,
        thought: usage.thought,
        child: None,
    })
}

fn succeeded(text: &PromptText, refusal: Option<&str>) -> Decision {
    let report = text.report();
    let mut notes = Vec::new();
    if report.as_ref().is_some_and(|report| !report.complete) {
        notes.push("report truncated".to_string());
    }
    if let Some(message) = refusal {
        notes.push(format!("a steer prompt was refused: {message}"));
    }
    let reason = if notes.is_empty() {
        "turn completed".to_string()
    } else {
        format!("turn completed ({})", notes.join("; "))
    };
    Decision {
        report,
        outcome: Outcome::Succeeded,
        reason,
    }
}

fn handoff_decision(stop: &str, text: &PromptText) -> Decision {
    if stop != "end_turn" {
        return expire(format_args!("turn ended {stop}"));
    }
    let Some(report) = text.report() else {
        return expire("turn returned no text");
    };
    Decision {
        report: Some(Report {
            text: format!("{HANDOFF_REPORT_HEADER}\n\n{}", report.text),
            complete: false,
        }),
        ..expire("report stored")
    }
}

/// A prompt error as a throttle mark: agy does not retry a prompt, so a
/// throttle that ends the run is final.
fn prompt_throttle(error: &RpcError) -> Option<Action> {
    classify_text(Some(&error.code.to_string()), &error.message).then_some(Action::Persist(
        NativeEvent::Throttled { will_retry: false },
    ))
}
