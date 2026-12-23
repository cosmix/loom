//! Cancel, the deadline and its hand-off prompt, the grace timer and a closed
//! transport. Hand-off endings use the Codex texts of `machine/handoff.rs`.

use std::fmt::Display;

use super::super::machine::{HANDOFF_PROMPT, HANDOFF_TURN_SECS};
use super::super::model::{NativeEvent, Outcome};
use super::prompts::SlotKind;
use super::{wire, AcpMachine, Action, Closed, Decision, Phase};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Handoff {
    /// No deadline has passed.
    Idle,
    /// The deadline cancelled the running prompt and its answer is awaited;
    /// a prompt sent before it would pre-empt it and blur the answers.
    AwaitCancelled,
    /// The hand-off prompt is sent.
    Active,
}

/// A `TimedOut` ending of the hand-off with `detail`.
pub(super) fn expire(detail: impl Display) -> Decision {
    Decision::plain(
        Outcome::TimedOut,
        format!("deadline expired; hand-off {detail}"),
    )
}

impl AcpMachine {
    pub(super) fn on_cancel(&mut self, reason: String) -> Vec<Action> {
        if self.closed.is_some() || self.decision.is_some() {
            return Vec::new();
        }
        let mut actions = vec![Action::Persist(NativeEvent::CancelRequested {
            reason: reason.clone(),
        })];
        self.closed = Some(Closed {
            outcome: Outcome::Cancelled,
            reason,
        });
        match self.phase {
            Phase::New => actions.extend(self.end(Outcome::Cancelled, "worker is closing")),
            Phase::Running => actions.extend(self.cancel_and_grace()),
            Phase::AwaitInit | Phase::AwaitSession | Phase::AwaitModel | Phase::Finished => {}
        }
        actions
    }

    pub(super) fn on_deadline(&mut self) -> Vec<Action> {
        if self.closed.is_some() || self.decision.is_some() || self.phase != Phase::Running {
            return Vec::new();
        }
        self.closed = Some(Closed {
            outcome: Outcome::TimedOut,
            reason: "deadline expired".into(),
        });
        self.handoff = Handoff::AwaitCancelled;
        let mut actions = vec![Action::Persist(NativeEvent::DeadlineExpired)];
        // NS9: every live child that advertises cancel is cancelled first.
        actions.extend(
            self.children
                .cancellable_live()
                .iter()
                .map(|child| Action::Send(wire::cancel(child))),
        );
        actions.extend(self.cancel_and_grace());
        actions
    }

    /// One `session/cancel` per run; the running prompt answers "cancelled".
    fn cancel_and_grace(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        if !self.cancel_sent && !self.slots.is_empty() {
            self.cancel_sent = true;
            actions.push(Action::Send(wire::cancel(&self.session_id)));
        }
        actions.push(Action::ArmGrace);
        actions
    }

    /// The cancelled prompt answered: ask the same session for the hand-off.
    pub(super) fn begin_handoff(&mut self) -> Vec<Action> {
        self.handoff = Handoff::Active;
        let (_, mut actions) = self.send_prompt(SlotKind::Handoff, &[HANDOFF_PROMPT.to_string()]);
        actions.push(Action::ArmHandoff);
        actions
    }

    /// A stored decision ends the run; otherwise the grace bounds only the
    /// cancel, and a running hand-off has its own timer.
    pub(super) fn on_grace(&mut self) -> Vec<Action> {
        if let Some(decision) = self.decision.take() {
            return self.finish_with(decision);
        }
        if self.closed.is_some() && self.handoff != Handoff::Active {
            self.end(Outcome::Cancelled, "interrupt grace elapsed")
        } else {
            Vec::new()
        }
    }

    pub(super) fn on_handoff_elapsed(&mut self) -> Vec<Action> {
        if self.handoff != Handoff::Active {
            return Vec::new();
        }
        // A hand-off decision already stored with its report is the result.
        if let Some(decision) = self.decision.take() {
            return self.finish_with(decision);
        }
        self.finish_with(expire(format_args!(
            "turn did not finish within {HANDOFF_TURN_SECS} s"
        )))
    }

    pub(super) fn on_transport_closed(&mut self) -> Vec<Action> {
        match self.decision.take() {
            Some(decision) => self.finish_with(decision),
            None => self.end(Outcome::Failed, "agy acp closed its output"),
        }
    }
}
