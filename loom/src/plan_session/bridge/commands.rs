//! The commands the server calls on a running session (send, withdraw, permission answers,
//! interrupt, end, child records, token transcripts) and the step plumbing every change of a
//! session goes through.
//!
//! A command changes the session under the lock and returns; host calls happen on the driver.

use std::path::PathBuf;
use std::time::Duration;

use super::registry::ChildRecord;
use super::session::{Phase, Queued, Session};
use super::{Bridge, BridgeConfig, BridgeError, BridgeEvent, EndCause, EndMode, SendOutcome};
use crate::plan_session::attachments::{parse_unwrapped, Attachment};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::{ChatDelta, DenyReason, FetchRule, SessionState};
use crate::plan_session::permission::{write_answer, Answer, Behavior};
use crate::process::ProcessIdentity;

/// Messages that may wait in the queue.
const MAX_QUEUED: usize = 20;
const HOLDER_GONE: &str = "the chat is closing: its holder is away";
const STOPPING: &str = "the server is stopping";
/// The holder is present when a pressure run pauses the chats: never the holder-away text.
pub(super) const PAUSING: &str = "the chat is pausing: a pressure run is starting";

/// What a step queued for the listeners, in order.
pub(super) enum Out {
    Event(BridgeEvent),
    Delta(Box<ChatDelta>),
    SessionDelta(String, Box<ChatDelta>),
}

/// Work a step leaves for after the lock: answer files and turn pins.
pub(super) enum Effect {
    Answer {
        dir: PathBuf,
        request_id: String,
        answer: Answer,
    },
    BeginPins {
        turn: String,
    },
    EndPins {
        turn: String,
    },
}

/// One locked step on a session: what it publishes and what it leaves for after the lock.
pub(super) struct Step {
    pub(super) out: Vec<Out>,
    pub(super) effects: Vec<Effect>,
    /// The session is the chat session: its deltas are published.
    pub(super) chat: bool,
    pub(super) rooms: bool,
    /// `BridgeConfig::standing_host_grants`: a fetch card may offer "Always allow <host>".
    pub(super) grants: bool,
}

impl Step {
    pub(super) fn new(chat: bool, rooms: bool, grants: bool) -> Self {
        Step {
            out: Vec::new(),
            effects: Vec::new(),
            chat,
            rooms,
            grants,
        }
    }

    pub(super) fn event(&mut self, event: BridgeEvent) {
        self.out.push(Out::Event(event));
    }
}

impl Bridge {
    /// Run `f` on a session under the lock, settle it and queue what it published; then run
    /// its effects. `None` without such a session; the string is the first failed answer.
    pub(super) fn with_session_io<R>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Session, &mut Step) -> R,
    ) -> Option<(R, Option<String>)> {
        self.with_gate(id, |session, step, _| f(session, step))
    }

    pub(super) fn with_session<R>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Session, &mut Step) -> R,
    ) -> Option<R> {
        self.with_session_io(id, f).map(|(result, _)| result)
    }

    pub(super) fn step(&self, id: &str, f: impl FnOnce(&mut Session, &BridgeConfig, &mut Step)) {
        let config = &self.config;
        self.with_session(id, |session, step| f(session, config, step));
    }

    /// Answer files and turn pins in step order; a turn's end runs `finish_turn` at once.
    pub(super) fn run_effects(&self, id: &str, effects: Vec<Effect>) -> Option<String> {
        let mut failed = None;
        for effect in effects {
            match effect {
                Effect::Answer {
                    dir,
                    request_id,
                    answer,
                } => {
                    if let Err(error) = write_answer(&dir, &request_id, &answer) {
                        tracing::warn!(session = %id, %request_id, %error, "answer not written");
                        if failed.is_none() {
                            failed = Some(format!("{error:#}"));
                        }
                    }
                }
                Effect::BeginPins { turn } => {
                    if let Some(pins) = &self.pins {
                        pins.begin_turn(&format!("{id}/{turn}"));
                    }
                }
                Effect::EndPins { turn } => {
                    let key = format!("{id}/{turn}");
                    let pinned = self.pins.as_ref().map(|pins| pins.end_turn(&key));
                    let pinned = pinned.unwrap_or_default();
                    self.lock().pins_ending -= 1;
                    self.with_session(id, |session, step| session.finish_turn(&turn, pinned, step));
                }
            }
        }
        failed
    }

    /// Remove a queued message; the one being delivered is no longer queued.
    pub fn withdraw(&self, id: &str, queue_id: &str) -> Result<(), BridgeError> {
        let withdrawn = self.with_gate(id, |session, step, gate| {
            if !session.accepts_input() {
                return Err(BridgeError::NotRunning);
            }
            let queue = &mut session.flow.delivery.queue;
            let at = queue.iter().position(|queued| queued.id == queue_id);
            let gone = || BridgeError::Refused("the message is no longer queued".to_owned());
            let at = at.ok_or_else(gone)?;
            queue.remove(at);
            if let Some(gate) = gate.filter(|_| at == 0 && session.flow.delivery.opening.is_none())
            {
                gate.cancel_wait(id);
            }
            session.publish_queue(step);
            Ok(())
        });
        self.flush();
        withdrawn.map_or(Err(BridgeError::NoSession), |(result, _)| result)
    }

    /// Allow, or deny with the holder's note; a closed card is refused (px-state-R03).
    pub fn answer_permission(
        &self,
        id: &str,
        request_id: &str,
        allow: bool,
        note: Option<String>,
    ) -> Result<(), BridgeError> {
        let policy = self.config.fetch_policy.get();
        let answered = self.with_session_io(id, |session, step| {
            let request = session.flow.requests.by_id.get(request_id);
            let Some(request) = request.filter(|request| request.open) else {
                let why = "the session no longer waits for this answer";
                return Err(BridgeError::Refused(why.to_owned()));
            };
            // A card left open from Ask must not outlive a Settings change to Only or Never.
            let settled = request
                .fetch
                .as_ref()
                .filter(|_| allow)
                .and_then(|fetch| policy.settle(fetch, false))
                .filter(|(rule, _)| matches!(rule, FetchRule::Only | FetchRule::Never));
            if let Some((rule, fetch)) = settled {
                let answer = super::fetches::rule_answer(rule, &fetch);
                session.answer(request_id, answer, false, step);
                return Ok(());
            }
            let (behavior, message, reason) = if allow {
                (Behavior::Allow, None, None)
            } else {
                (Behavior::Deny, note, Some(DenyReason::Holder))
            };
            let answer = Answer {
                behavior,
                message,
                reason,
            };
            session.answer(request_id, answer, false, step);
            Ok(())
        });
        self.flush();
        super::fetches::io_outcome(answered)
    }

    /// Start ending a session; returns the queued texts it will not deliver.
    pub fn end(
        &self,
        id: &str,
        mode: EndMode,
        cause: EndCause,
    ) -> Result<Vec<String>, BridgeError> {
        self.end_bounded(id, mode, cause, None)
    }

    /// `end` whose final write must finish within `bound` instead of the configured
    /// `final_write_bound`. A later call may lower the bound, never raise it.
    pub fn end_within(
        &self,
        id: &str,
        mode: EndMode,
        cause: EndCause,
        bound: Duration,
    ) -> Result<Vec<String>, BridgeError> {
        self.end_bounded(id, mode, cause, Some(bound))
    }

    fn end_bounded(
        &self,
        id: &str,
        mode: EndMode,
        cause: EndCause,
        bound: Option<Duration>,
    ) -> Result<Vec<String>, BridgeError> {
        let ended = self.with_session(id, |session, step| {
            let texts = session.request_end(mode, cause, step)?;
            if let Some(bound) = bound {
                session.bound_end(bound);
            }
            Ok(texts)
        });
        self.flush();
        ended.unwrap_or(Err(BridgeError::NoSession))
    }

    /// Record a process started for the session (kept by a marker end, terminated otherwise).
    pub fn record_child(
        &self,
        id: &str,
        label: &str,
        identity: ProcessIdentity,
    ) -> Result<(), BridgeError> {
        let child = ChildRecord {
            label: label.to_owned(),
            pid: identity.pid,
            start_time: identity.start_time,
        };
        let recorded = self.with_session(id, |session, _| {
            if !matches!(session.phase, Phase::Live) {
                return Err(BridgeError::NotRunning);
            }
            session.record.children.push(child);
            session.record_dirty = true;
            Ok(())
        });
        recorded.unwrap_or(Err(BridgeError::NoSession))
    }

    /// Also tail `path` and add each line's usage to the open turn (px-seams-15).
    pub fn add_token_transcript(&self, id: &str, path: PathBuf) -> Result<(), BridgeError> {
        let added = self.with_session(id, |session, _| {
            if !session.active() {
                return Err(BridgeError::NotRunning);
            }
            if !session.token_paths.contains(&path) {
                session.token_paths.push(path);
            }
            Ok(())
        });
        added.unwrap_or(Err(BridgeError::NoSession))
    }
}

impl Session {
    /// Neither ending nor ended: sends and withdrawals are taken.
    pub(super) fn accepts_input(&self) -> bool {
        let ended = matches!(self.state(), SessionState::Ended | SessionState::Failed);
        let torn = matches!(self.phase, Phase::TearingDown);
        self.flow.ending.plan.is_none() && self.active() && !torn && !ended
    }

    pub(super) fn send(
        &mut self,
        text: String,
        attachments: Vec<Attachment>,
        step: &mut Step,
    ) -> Result<SendOutcome, BridgeError> {
        if !self.accepts_input() {
            return Err(BridgeError::NotRunning);
        }
        let idle = matches!(self.phase, Phase::Live) && self.state() == SessionState::Idle;
        let waits = self.flow.delivery.paused
            || self.flow.delivery.quiet_until.is_some()
            || self.flow.delivery.skip_delivery;
        let busy = self.flow.delivery.delivering.is_some() || self.flow.delivery.opening.is_some();
        if idle && !waits && !busy && self.flow.delivery.queue.is_empty() {
            // Pasted at the next tick: the class check of a queued item at delivery, now.
            let slash = match self.slash_of(&parse_unwrapped(&text).0) {
                Some(Err(reason)) => return Err(BridgeError::Refused(reason)),
                slash => slash.and_then(Result::ok),
            };
            if step.rooms {
                return self.enqueue(text, attachments, step);
            }
            let mut delivering = self
                .delivery(text, attachments, None, step)
                .with_slash(slash);
            let item_id = delivering.item_ids.first().cloned().unwrap_or_default();
            delivering.send_id = Some(item_id.clone());
            self.flow.delivery.delivering = Some(delivering);
            return Ok(SendOutcome::Delivering { item_id });
        }
        self.enqueue(text, attachments, step)
    }

    fn enqueue(
        &mut self,
        text: String,
        attachments: Vec<Attachment>,
        step: &mut Step,
    ) -> Result<SendOutcome, BridgeError> {
        if self.flow.delivery.queue.len() >= MAX_QUEUED {
            let why = format!("at most {MAX_QUEUED} messages can wait");
            return Err(BridgeError::Refused(why));
        }
        let queue_id = self.next_id("q-");
        let (user_text, _) = parse_unwrapped(&text);
        let id = queue_id.clone();
        let queued = Queued {
            id,
            text,
            user_text,
            attachments,
        };
        // A room worker returns the timed-out head and explicitly hands off its successor.
        if step.rooms {
            self.flow.delivery.paused = false;
        }
        self.flow.delivery.queue.push_back(queued);
        self.publish_queue(step);
        Ok(SendOutcome::Queued { queue_id })
    }

    fn request_end(
        &mut self,
        mode: EndMode,
        cause: EndCause,
        step: &mut Step,
    ) -> Result<Vec<String>, BridgeError> {
        let ended = matches!(self.state(), SessionState::Ended | SessionState::Failed);
        // A preparing session takes the plan now; its launch is skipped and the driver tears
        // it down once `ready` hands it over (`end_due` on an unlaunched session).
        if ended || !self.active() || matches!(self.phase, Phase::TearingDown) {
            return Err(BridgeError::NotRunning);
        }
        let deny_new = match cause {
            EndCause::GraceExpired => Some((DenyReason::Holder, HOLDER_GONE)),
            EndCause::Draining => Some((DenyReason::ServerStopping, STOPPING)),
            EndCause::Paused => Some((DenyReason::SessionEnded, PAUSING)),
            EndCause::Holder | EndCause::Caller | EndCause::Agent => None,
        };
        // A pressure session never gets a closing message: its final write is a teardown.
        let mode = match self.kind {
            SessionKind::Pressure { .. } => EndMode::Teardown,
            _ => mode,
        };
        self.plan_end(mode, cause, deny_new);
        if let Some((reason, message)) = deny_new {
            self.deny_open(reason, message, step);
        }
        Ok(self.return_unsent(step))
    }
}
