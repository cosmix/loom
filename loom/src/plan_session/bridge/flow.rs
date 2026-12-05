//! The conversation flow: what the driver pastes into the pane (the opening, the queue, the
//! closing message), the Enter that submits a paste, and the Escape press. How a paste is
//! confirmed or times out is `confirm.rs`; an opening pasted but not submitted is `opening.rs`.

use std::sync::{atomic::Ordering, Arc};
use std::time::{Duration, Instant};

use super::commands::Step;
use super::gate::TurnGate;
use super::session::{Closing, Delivering, PasteControl, Phase, Queued, Session, Slash};
use super::{Bridge, EndMode};
use crate::plan_session::attachments::{parse_unwrapped, Attachment};
use crate::plan_session::input::{check_delivered, match_key, sanitize};
use crate::plan_session::model::{
    Activity, CommandRef, Delivery, FailureKind, Item, NoticeKind, Origin, SessionState,
};
use crate::plan_session::state::Input;
use crate::plan_session::transcript::{cap_chars, LINE_CHARS};

/// The pause between a paste and the Enter that submits it. Claude Code takes a bracketed paste
/// into its input box asynchronously; an Enter that reaches the pane before the paste is in the
/// box is lost, and the text sits typed but never submitted. The bridge presses Enter again for
/// an opening that still has no `UserPromptSubmit`.
pub(super) const ENTER_AFTER_PASTE: Duration = Duration::from_millis(150);

/// A paste the driver claimed.
struct Paste {
    control: Arc<PasteControl>,
    closing: bool,
    feature: Option<String>,
    socket: String,
    target: String,
    text: String,
}

impl Bridge {
    /// Paste the opening, the queue head or the closing message when the session can take it.
    pub(super) fn deliver_step(&self, id: &str) {
        self.opening_step(id);
        let due = self.with_session(id, |session, _| session.closing_due());
        // The closing text is read outside the lock: the closure belongs to the server.
        let closing = (due == Some(true)).then(|| (self.config.closing_message)());
        let taken = self.with_gate(id, |session, step, gate| {
            session.take_paste(closing, step, gate)
        });
        let Some((Some(paste), _)) = taken else {
            return;
        };
        if !paste.closing {
            if let Some(pins) = &self.pins {
                pins.before_turn(id, paste.feature.as_deref());
            }
        }
        let pasted = {
            let _guard = super::guard(&paste.control.in_progress);
            if paste.control.cancelled.load(Ordering::Acquire) {
                return;
            }
            self.host.deliver(&paste.socket, &paste.target, &paste.text)
        };
        let pasted = pasted.map_err(|error| format!("{error:#}"));
        let failed = self.with_session(id, |session, step| {
            // Stop took the delivery while the host was pasting. This driver
            // records the outcome before reading any hook or transcript record.
            if paste.control.cancelled.load(Ordering::Acquire) {
                if pasted.is_ok() {
                    session.remember_stopped_prompt(match_key(&parse_unwrapped(&paste.text).0));
                }
                return None;
            }
            session.pasted(pasted, step)
        });
        if let Some(Some(message)) = failed {
            self.fail_live(id, Input::SpawnFailed, FailureKind::Spawn, message);
        }
    }

    /// Press the Enter that submits the last paste once it is due. A deadline rather than a
    /// sleep: one tick serves every session. A failed Enter is only logged (the missing
    /// `UserPromptSubmit` times the delivery out).
    pub(super) fn enter_step(&self, id: &str) {
        let claim = self.with_session(id, |session, _| session.claim_enter(Instant::now()));
        if let Some(Some((socket, target))) = claim {
            if let Err(error) = self.host.submit_paste(&socket, &target) {
                tracing::warn!(session = %id, %error, "cannot submit the paste");
            }
        }
    }

    /// Press Escape for an interrupt the command accepted.
    pub(super) fn press_step(&self, id: &str) {
        let claim = self.with_session(id, |session, _| {
            let due = session.flow.turn.press_pending && matches!(session.phase, Phase::Live);
            session.flow.turn.press_pending = false;
            due.then(|| (session.socket().to_owned(), session.target().to_owned()))
        });
        if let Some(Some((socket, target))) = claim {
            if let Err(error) = self.host.interrupt(&socket, &target) {
                tracing::warn!(session = %id, %error, "cannot interrupt the session");
            }
        }
    }
}

impl Session {
    /// The pane whose paste is due its Enter; only a live session is pressed.
    fn claim_enter(&mut self, now: Instant) -> Option<(String, String)> {
        if !matches!(self.phase, Phase::Live) {
            return None;
        }
        self.flow.delivery.enter_due.take_if(|due| *due <= now)?;
        Some((self.socket().to_owned(), self.target().to_owned()))
    }

    /// Ending, idle, opened, with its closing message not yet sent. A session whose opening
    /// never went out had no turn: `end_due` tears it down instead.
    fn closing_due(&self) -> bool {
        matches!(self.phase, Phase::Live)
            && self.flow.delivery.enter_due.is_none()
            && self.flow.delivery.opening.is_none()
            && self.flow.delivery.delivering.is_none()
            && self.closing() == Some(Closing::NotSent)
            && self.machine.activity() == Activity::Idle
    }

    fn take_paste(
        &mut self,
        closing: Option<String>,
        step: &mut Step,
        gate: Option<&mut TurnGate>,
    ) -> Option<Paste> {
        // The next paste must not reach the pane before the last one's Enter.
        if !matches!(self.phase, Phase::Live) || self.flow.delivery.enter_due.is_some() {
            return None;
        }
        if self.flow.delivery.delivering.is_none() {
            self.flow.delivery.delivering = match closing.filter(|_| self.closing_due()) {
                Some(text) => self.closing_delivery(text, step),
                None => self.next_delivery(step, gate),
            };
        }
        let ending = self.flow.ending.plan.is_some();
        let ready = if ending {
            self.machine.activity() == Activity::Idle
        } else {
            self.state() == SessionState::Idle
        };
        let delivering = self.flow.delivery.delivering.as_mut()?;
        // While ending only the closing message goes out (px-state-07).
        if delivering.sent_at.is_some() || !ready || (ending && !delivering.closing) {
            return None;
        }
        if step.rooms && self.flow.turn.id.is_none() {
            self.flow.turn.pressed = false;
        }
        delivering.sent_at = Some(Instant::now());
        Some(Paste {
            control: delivering.control.clone(),
            closing: delivering.closing,
            feature: self.record.feature.clone(),
            socket: self.record.socket.clone(),
            target: self.record.tmux_session.clone(),
            text: delivering.text.clone(),
        })
    }

    /// The opening first, then the queue head unless the queue waits (px-state-04, -08).
    fn next_delivery(
        &mut self,
        step: &mut Step,
        gate: Option<&mut TurnGate>,
    ) -> Option<Delivering> {
        if self.flow.ending.plan.is_some()
            || self.state() != SessionState::Idle
            || (step.rooms && self.flow.turn.slot_required)
        {
            return None;
        }
        if self.flow.delivery.opening.is_some() {
            if !self.claim_slot(gate, step) {
                return None;
            }
            let opening = self.flow.delivery.opening.take()?;
            let mut delivering = self.opening_delivery(opening, step);
            delivering.opening = Some(0);
            return Some(delivering);
        }
        let skip = std::mem::take(&mut self.flow.delivery.skip_delivery);
        let waits = self.flow.delivery.paused || self.flow.delivery.quiet_until.is_some();
        if skip || waits || self.flow.delivery.queue.is_empty() {
            return None;
        }
        if !self.claim_slot(gate, step) {
            return None;
        }
        let taken = self.next_queued(step);
        self.publish_queue(step);
        let (queued, slash) = taken?;
        let mut delivering = self.delivery(queued.text, queued.attachments, None, step);
        delivering.send_id = Some(queued.id);
        Some(delivering.with_slash(slash))
    }

    /// The queue head the session's table lets through now, with the command it names. A slash
    /// item the table refuses now is dropped, never pasted, with a notice naming it, and the
    /// next item is eligible at once (B-D2, "Checked again at delivery").
    fn next_queued(&mut self, step: &mut Step) -> Option<(Queued, Option<Slash>)> {
        while let Some(queued) = self.flow.delivery.queue.pop_front() {
            match self.slash_of(&queued.user_text) {
                Some(Err(reason)) => {
                    let line = queued.user_text.lines().next().unwrap_or_default();
                    let text = format!("Not sent ({reason}): {}", cap_chars(line, LINE_CHARS));
                    self.notice(NoticeKind::Info, &text, step);
                }
                slash => return Some((queued, slash.and_then(Result::ok))),
            }
        }
        None
    }

    /// The closing message, sanitised and bounded like every paste. One that cannot be sent is
    /// never pasted: the final write turns into a teardown, and the log and the chat say why.
    fn closing_delivery(&mut self, text: String, step: &mut Step) -> Option<Delivering> {
        let text = sanitize(&text);
        if let Err(refusal) = check_delivered(&text) {
            tracing::warn!(session = %self.id, %refusal, "the closing message cannot be sent");
            let why = format!("The closing message cannot be sent: {refusal}");
            self.notice(NoticeKind::Info, &why, step);
            if let Some(plan) = &mut self.flow.ending.plan {
                (plan.mode, plan.closing) = (EndMode::Teardown, Closing::Skip);
            }
            return None;
        }
        self.mapper.expect_closing(text.clone());
        if let Some(plan) = &mut self.flow.ending.plan {
            plan.closing = Closing::Sent;
        }
        let mut delivering = self.delivery(text, Vec::new(), Some(Origin::Closing), step);
        delivering.closing = true;
        Some(delivering)
    }

    /// A `sent` user item `s-<n>` for `text` (sanitised, attachment block included).
    pub(super) fn delivery(
        &mut self,
        text: String,
        attachments: Vec<Attachment>,
        origin: Option<Origin>,
        step: &mut Step,
    ) -> Delivering {
        // The server's own `format_message` output, never wrapped: a typed wrapper stays.
        let (user_text, _) = parse_unwrapped(&text);
        let item_id = self.sent_item(user_text, attachments, origin, step);
        self.delivering(vec![item_id], text)
    }

    /// Adds the `sent` user item `s-<n>` showing `text` and returns its id.
    pub(super) fn sent_item(
        &mut self,
        text: String,
        attachments: Vec<Attachment>,
        origin: Option<Origin>,
        step: &mut Step,
    ) -> String {
        let id = self.next_id("s-");
        let item = Item::User {
            id: id.clone(),
            text,
            attachments,
            delivery: Delivery::Sent,
            origin,
            command: None,
        };
        let deltas = self.mapper.add_server_item(item);
        self.emit(deltas, step);
        id
    }

    /// The delivery of the pasted `text`, whose sent items are `item_ids`.
    pub(super) fn delivering(&self, item_ids: Vec<String>, text: String) -> Delivering {
        let match_text = match_key(&parse_unwrapped(&text).0);
        Delivering {
            control: Default::default(),
            reached_pane: false,
            send_id: None,
            item_ids,
            text,
            match_text,
            sent_at: None,
            closing: false,
            opening: None,
            slash: None,
            local: None,
        }
    }

    /// A failed paste turns the delivery undelivered and pauses the queue; a failed opening
    /// returns the failure the session ends with, since no turn ever ran to close it.
    fn pasted(&mut self, pasted: Result<(), String>, step: &mut Step) -> Option<String> {
        let delivery = self.flow.delivery.delivering.as_mut()?;
        match pasted {
            Ok(()) => {
                delivery.reached_pane = true;
                self.flow.delivery.enter_due = Some(Instant::now() + ENTER_AFTER_PASTE);
                if delivery.is_compact() {
                    self.machine.apply(Input::CompactDelivered);
                }
                None
            }
            Err(error) => {
                tracing::warn!(session = %self.id, %error, "cannot paste into the session");
                let failed = self.flow.delivery.delivering.take()?;
                self.set_delivery(&failed.item_ids, Delivery::Undelivered, step);
                self.flow.delivery.paused = true;
                let why = format!("the opening message cannot be sent: {error}");
                failed.opening.is_some().then_some(why)
            }
        }
    }

    pub(super) fn set_delivery(
        &mut self,
        item_ids: &[String],
        delivery: Delivery,
        step: &mut Step,
    ) {
        for item_id in item_ids {
            self.update_user(item_id, step, |shown, _| *shown = delivery);
        }
    }

    /// Change the delivery or the command of user item `item_id` and publish it.
    pub(super) fn update_user(
        &mut self,
        item_id: &str,
        step: &mut Step,
        change: impl FnOnce(&mut Delivery, &mut Option<CommandRef>),
    ) {
        let found = self
            .mapper
            .turns()
            .iter()
            .flat_map(|turn| &turn.items)
            .find(|item| matches!(item, Item::User { id, .. } if id == item_id))
            .cloned();
        if let Some(mut item) = found {
            if let Item::User {
                delivery, command, ..
            } = &mut item
            {
                change(delivery, command);
            }
            let deltas = self.mapper.replace_server_item(item);
            self.emit(deltas, step);
        }
    }

    /// The queue and a message not yet pasted go back to the caller (px-state-07).
    pub(super) fn return_unsent(&mut self, step: &mut Step) -> Vec<String> {
        let mut texts = self.take_queue(step);
        let unsent = self.flow.delivery.delivering.as_ref();
        if unsent.is_some_and(|d| d.sent_at.is_none() && !d.closing) {
            if let Some(unsent) = self.flow.delivery.delivering.take() {
                self.set_delivery(&unsent.item_ids, Delivery::Undelivered, step);
                texts.insert(0, parse_unwrapped(&unsent.text).0);
            }
        }
        texts
    }

    fn take_queue(&mut self, step: &mut Step) -> Vec<String> {
        if self.flow.delivery.queue.is_empty() {
            return Vec::new();
        }
        let texts: Vec<String> = self
            .flow
            .delivery
            .queue
            .drain(..)
            .map(|q| q.user_text)
            .collect();
        self.publish_queue(step);
        texts
    }
}
