//! The hand-off turn: after a deadline interrupts the running turn, the same
//! thread reports its partial work. Every ending here goes through `finish`
//! with `TimedOut` and its own reason; `end` would substitute the closed one.

use std::fmt::Display;

use super::{Action, Machine, Outcome};

/// How long the hand-off turn after a deadline may run.
pub const HANDOFF_TURN_SECS: u64 = 90;
/// First line of a hand-off report.
pub const HANDOFF_REPORT_HEADER: &str = "TIMED OUT: partial work";
/// The text of the hand-off turn.
pub const HANDOFF_PROMPT: &str = "The deadline for this task has passed and your previous turn \
was interrupted. Do not run commands and do not edit files. Write a hand-off for the worker who \
continues this task, in three sections. Finished: what is complete, naming each file. Remaining: \
what is left, in the order it should be done. Notes: what a successor must know, such as \
decisions taken, files left in a partial state, failing tests and traps.";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Handoff {
    /// No deadline has passed; a closing worker asks for nothing more.
    Idle,
    /// The deadline passed and the interrupted turn has not completed.
    AwaitInterrupted,
    /// The hand-off turn is requested or running.
    Active,
}

impl Machine {
    /// A turn ended while the worker is closing.
    pub(super) fn on_closing_turn_completed(&mut self, turn_id: &str, status: &str) -> Vec<Action> {
        match self.handoff {
            Handoff::Idle => self.end(Outcome::Cancelled, "worker is closing"),
            Handoff::AwaitInterrupted => self.begin_handoff(),
            Handoff::Active => self.end_handoff(turn_id, status),
        }
    }

    /// The interrupted turn ended: ask the same thread for the hand-off.
    /// A `turn/start` sent while a turn is active would only add input to it,
    /// so this must not run before that turn's `turn/completed`.
    pub(super) fn begin_handoff(&mut self) -> Vec<Action> {
        let Some(thread_id) = self.thread_id.clone() else {
            return self.end(Outcome::Cancelled, "worker is closing");
        };
        self.handoff = Handoff::Active;
        vec![
            self.turn_request(&thread_id, &[HANDOFF_PROMPT.to_string()]),
            Action::ArmHandoff,
        ]
    }

    /// The hand-off turn ended with `status`.
    pub(super) fn end_handoff(&mut self, turn_id: &str, status: &str) -> Vec<Action> {
        if status != "completed" {
            return self.expire(format_args!("turn ended {status}"));
        }
        self.report.mark_completed(turn_id);
        let Some((answer, _)) = self
            .report
            .report()
            .filter(|(text, _)| !text.trim().is_empty())
        else {
            return self.expire("turn returned no text");
        };
        let mut actions = vec![Action::StoreReport {
            text: format!("{HANDOFF_REPORT_HEADER}\n\n{answer}"),
            complete: false,
        }];
        actions.extend(self.expire("report stored"));
        actions
    }

    pub(super) fn on_handoff_elapsed(&mut self) -> Vec<Action> {
        if self.handoff != Handoff::Active {
            return Vec::new();
        }
        self.expire(format_args!(
            "turn did not finish within {HANDOFF_TURN_SECS} s"
        ))
    }

    /// The `turn/start` of the hand-off was refused.
    pub(super) fn handoff_refused(&mut self, message: &str) -> Vec<Action> {
        self.expire(format_args!("turn refused: {message}"))
    }

    fn expire(&mut self, detail: impl Display) -> Vec<Action> {
        self.finish(
            Outcome::TimedOut,
            format!("deadline expired; hand-off {detail}"),
        )
    }
}
