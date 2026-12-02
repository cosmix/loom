//! How a paste is confirmed, by its `UserPromptSubmit` or its transcript record, possibly late,
//! and how it times out. What the driver pastes is `flow.rs`.

use std::time::Instant;

use super::commands::Step;
use super::session::{Closing, Delivering, Session};
use super::BridgeConfig;
use crate::plan_session::attachments::parse_message;
use crate::plan_session::input::match_key;
use crate::plan_session::model::Delivery;
use crate::plan_session::transcript::BACKGROUND_TAGS;

/// Deliveries that timed out and may still be confirmed late.
const UNDELIVERED_KEPT: usize = 8;

/// The prompt Claude Code submits for a background task's `<task-notification>` or an
/// agent's `<agent-message>` hand-back (probe P1), or a message that starts the same way.
fn background_prompt(prompt: &str) -> bool {
    let lead = prompt.trim_start();
    BACKGROUND_TAGS.iter().any(|tag| lead.starts_with(tag))
}

impl Session {
    /// No `UserPromptSubmit` within the timeout: undelivered, and the queue waits. A Summary
    /// session's opening fails the session instead (`Bridge::opening_step`).
    pub(super) fn time_out_delivery(
        &mut self,
        config: &BridgeConfig,
        now: Instant,
        step: &mut Step,
    ) {
        let overdue = self
            .waited(now)
            .is_some_and(|waited| waited >= config.delivery_timeout);
        if !overdue || self.opening_fails() {
            return;
        }
        if let Some(late) = self.flow.delivery.delivering.take() {
            self.set_delivery(&late.item_ids, Delivery::Undelivered, step);
            self.flow.delivery.undelivered.push(late);
            if self.flow.delivery.undelivered.len() > UNDELIVERED_KEPT {
                self.flow.delivery.undelivered.remove(0);
            }
            self.flow.delivery.paused = true;
        }
    }

    /// A `UserPromptSubmit`: the pasted message arrived, or a late one (matched by its text).
    /// A background task's prompt confirms only a message with its text (one the user wrote
    /// starting with the same tag): Claude Code can start that turn between the bridge's idle
    /// and the paste, and the pasted message then waits behind it unsubmitted. A local command
    /// fires no prompt, so none confirms it; any prompt but its own settles one that runs.
    pub(super) fn confirm_prompt(&mut self, prompt: Option<&str>, step: &mut Step) {
        let text = prompt.map(|prompt| match_key(&parse_message(prompt).0));
        if self.own_local_prompt(text.as_deref()) {
            return;
        }
        self.settle_now();
        let background = prompt.is_some_and(background_prompt);
        let ours = |d: &Delivering| {
            let typed = !background || text.as_deref() == Some(&d.match_text);
            d.sent_at.is_some() && d.local.is_none() && typed
        };
        if self.flow.delivery.delivering.as_ref().is_some_and(ours) {
            if let Some(done) = self.flow.delivery.delivering.take() {
                self.delivered(&done.item_ids, done.closing, step);
                self.await_record(done);
            }
        } else if let Some(text) = text {
            self.late_confirm(&text, true, step);
        }
    }

    /// The transcript's user record of a delivery (the mapper already replaced its item). A
    /// slash delivery is left to its prompt and command records: a record body is no typed line.
    pub(super) fn confirm_text(&mut self, text: &str, step: &mut Step) {
        let ours =
            |d: &Delivering| d.sent_at.is_some() && d.slash.is_none() && d.match_text == text;
        if self.flow.delivery.delivering.as_ref().is_some_and(ours) {
            if let Some(done) = self.flow.delivery.delivering.take() {
                self.delivered(&done.item_ids, done.closing, step);
            }
        } else {
            self.late_confirm(text, false, step);
        }
    }

    /// A timed-out delivery confirmed after all by its text (a slash one only by its `prompt`,
    /// a local one never); a late closing message still closes.
    fn late_confirm(&mut self, text: &str, prompt: bool, step: &mut Step) {
        let waiting = |d: &Delivering| {
            let by_text = prompt || d.slash.is_none();
            d.match_text == text && d.local.is_none() && by_text
        };
        let found = self.flow.delivery.undelivered.iter().rposition(waiting);
        if let Some(at) = found {
            let late = self.flow.delivery.undelivered.remove(at);
            self.delivered(&late.item_ids, late.closing, step);
            self.await_record(late);
        }
    }

    pub(super) fn delivered(&mut self, item_ids: &[String], closing: bool, step: &mut Step) {
        self.set_delivery(item_ids, Delivery::Delivered, step);
        if let Some(plan) = self.flow.ending.plan.as_mut().filter(|_| closing) {
            plan.closing = Closing::Confirmed;
        }
    }
}
