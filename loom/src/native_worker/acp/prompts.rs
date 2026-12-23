//! Prompt slots: every session/prompt loom sent and has not seen answered,
//! oldest first, each with its own text; and the control messages that send
//! prompts (steer) or wait for the next one (next turn).
//!
//! agy writes one ordered stream and answers a pre-empted prompt before the
//! pre-empting one runs, so every `session/update` (it carries no prompt id)
//! belongs to the oldest outstanding slot. Nothing moves between slots later.

use super::super::machine::messages::message_action;
use super::super::model::{ControlMessage, Delivery, MessageState, NativeEvent};
use super::answers::usage_action;
use super::report::PromptText;
use super::{wire, AcpMachine, Action, Phase, Request};

/// Most prompts outstanding at once; a steer beyond it is rejected.
pub const MAX_PROMPTS_IN_FLIGHT: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SlotKind {
    Task,
    NextTurn,
    Steer { message_id: String },
    Handoff,
}

/// One outstanding prompt.
pub(super) struct Slot {
    pub rpc_id: u64,
    pub turn_id: String,
    pub kind: SlotKind,
    pub text: PromptText,
    /// The usage already journaled for this turn's `Usage` events.
    pub usage: wire::PromptUsage,
}

/// A prompt that answered while a newer one was outstanding: what it said and
/// how it stopped, applied if every newer prompt is refused.
pub(super) struct Held {
    pub kind: SlotKind,
    pub stop: String,
    pub text: PromptText,
}

impl AcpMachine {
    /// Sends one session/prompt of `texts` as a new slot; returns its turn id
    /// (`p<request id>`) and the send plus its `TurnStarted`.
    pub(super) fn send_prompt(
        &mut self,
        kind: SlotKind,
        texts: &[String],
    ) -> (String, Vec<Action>) {
        let id = self.correlator.register(Request::Prompt);
        let turn_id = format!("p{id}");
        self.slots.push(Slot {
            rpc_id: id,
            turn_id: turn_id.clone(),
            kind,
            text: PromptText::default(),
            usage: wire::PromptUsage::default(),
        });
        let actions = vec![
            Action::Send(wire::prompt(id, &self.session_id, texts)),
            Action::Persist(NativeEvent::TurnStarted {
                turn_id: turn_id.clone(),
            }),
        ];
        (turn_id, actions)
    }

    /// Adds an update's text to the oldest slot, and journals the growth of
    /// its turn usage; dropped when there is no slot.
    pub(super) fn on_notification(
        &mut self,
        method: &str,
        params: &serde_json::Value,
    ) -> Vec<Action> {
        if self.phase != Phase::Running {
            return Vec::new();
        }
        let update = wire::parse_update(method, params, &self.session_id);
        let (model, effort) = (self.config.model.clone(), self.config.effort.clone());
        let Some(slot) = self.slots.first_mut() else {
            return Vec::new();
        };
        match update {
            wire::Update::Text(text) => slot.text.push(&text),
            wire::Update::Tool => slot.text.tool_started(),
            wire::Update::Usage(snapshot) => {
                // NS7: per-call rows came first and count this turn; a snapshot would count it again.
                if self.children.own_calls_counted(&slot.turn_id) {
                    return Vec::new();
                }
                let delta = snapshot.minus(slot.usage);
                if delta.is_zero() {
                    return Vec::new();
                }
                // Keep the larger of each field so a snapshot that dips cannot
                // be counted twice when it grows back.
                slot.usage = wire::PromptUsage::max(snapshot, slot.usage);
                return vec![usage_action(&slot.turn_id, model, effort, delta)];
            }
            wire::Update::Other => {}
        }
        Vec::new()
    }

    pub(super) fn on_control(&mut self, message: ControlMessage) -> Vec<Action> {
        if !self.messages.is_new(&message.message_id) {
            return Vec::new();
        }
        match message.delivery {
            Delivery::Steer => self.steer(message),
            Delivery::NextTurn if self.closed.is_some() => {
                vec![rejected(&message.message_id, "worker is closing")]
            }
            Delivery::NextTurn => vec![self.messages.enqueue(&message)],
        }
    }

    /// A steer is a new prompt that pre-empts the running one. Nothing about
    /// the running prompt is reset, so a refusal can fall back to it.
    fn steer(&mut self, message: ControlMessage) -> Vec<Action> {
        let running = self.phase == Phase::Running
            && self.closed.is_none()
            && self.decision.is_none()
            && !self.slots.is_empty();
        if !running {
            return vec![rejected(&message.message_id, "no active turn")];
        }
        if self.slots.len() >= MAX_PROMPTS_IN_FLIGHT {
            return vec![rejected(&message.message_id, "too many prompts in flight")];
        }
        let kind = SlotKind::Steer {
            message_id: message.message_id.clone(),
        };
        let (turn_id, sent) = self.send_prompt(kind, &[message.text]);
        let mut actions = vec![self.messages.begin_steer(&message.message_id, &turn_id)];
        actions.extend(sent);
        actions
    }

    /// Sends the queued next-turn messages as one prompt.
    pub(super) fn send_next_turn(&mut self) -> Vec<Action> {
        let (texts, mut actions) = self.messages.dispatch_queued();
        actions.extend(self.send_prompt(SlotKind::NextTurn, &texts).1);
        actions
    }
}

fn rejected(message_id: &str, detail: &str) -> Action {
    message_action(
        message_id,
        MessageState::Rejected,
        None,
        Some(detail.into()),
    )
}
