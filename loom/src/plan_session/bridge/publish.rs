//! How a session publishes itself: its view, state events, turns and queue.

use chrono::Utc;

use super::commands::{Out, Step};
use super::session::{stamp, Queued, Session};
use super::{guard, Bridge, BridgeEvent, SessionListener};
use crate::plan_session::model::{
    ChatDelta, EndedChat, QueuedMessage, SessionState, SessionView, Turn,
};
use crate::plan_session::{kind::SessionKind, model::ChatSnapshot};
use std::sync::Arc;

/// A queued message's first line in the queue list.
const FIRST_LINE_CHARS: usize = 120;

impl Session {
    pub(super) fn view(&self) -> SessionView {
        SessionView {
            id: self.id.clone(),
            kind: self.kind.label().to_owned(),
            state: self.state(),
            name: self.name.clone(),
            model: self.model.clone(),
            socket: self.record.socket.clone(),
            holder: None,
            away_until: None,
            queued: u32::try_from(self.flow.delivery.queue.len()).unwrap_or(u32::MAX),
            started_at: self.record.started_at.clone(),
            state_since: self.shown.since.clone(),
            working_since: self.shown.working_since.clone(),
            last_activity: self.mapper.last_main_record_at().map(stamp),
            failure: self.failure.clone(),
            offer: self.offer.clone(),
            feature: self.record.feature.clone(),
            plan: self.record.plan.clone(),
            fetch_grant: self.flow.requests.fetch_grant,
        }
    }

    /// Publish a state change as an event and a changed view as a `Session` delta.
    pub(super) fn sync(&mut self, step: &mut Step) {
        let state = self.state();
        if state != self.shown.state {
            let now = stamp(Utc::now());
            let busy = |state: SessionState| {
                matches!(state, SessionState::Working | SessionState::Permission)
            };
            if !busy(state) {
                self.shown.working_since = None;
            } else if !busy(self.shown.state) {
                self.shown.working_since = Some(now.clone());
            }
            self.shown.state = state;
            self.shown.since = now;
            let id = self.id.clone();
            step.event(BridgeEvent::State { id, state });
        }
        if step.chat {
            let view = self.view();
            if self.shown.view.as_ref() != Some(&view) {
                let session = view.clone();
                step.delta(&self.id, ChatDelta::Session { session });
                self.shown.view = Some(view);
            }
        }
    }

    /// Publish mapper deltas, with the bridge's changed files on every turn update.
    pub(super) fn emit(&self, deltas: Vec<ChatDelta>, step: &mut Step) {
        if !step.chat {
            return;
        }
        for mut delta in deltas {
            if let ChatDelta::TurnUpdated {
                turn_id,
                changed_files,
                ..
            } = &mut delta
            {
                if let Some(changed) = self.flow.turn.changed.get(turn_id.as_str()) {
                    changed_files.clone_from(changed);
                }
            }
            step.delta(&self.id, delta);
        }
    }

    pub(super) fn publish_queue(&self, step: &mut Step) {
        if step.chat {
            let queue = self.queue_view(true);
            step.delta(&self.id, ChatDelta::Queue { queue });
        }
    }

    pub(super) fn turns(&self) -> Vec<Turn> {
        let mut turns = self.mapper.turns().to_vec();
        for turn in &mut turns {
            if let Some(changed) = self.flow.turn.changed.get(&turn.id) {
                turn.changed_files.clone_from(changed);
            }
        }
        turns
    }

    pub(super) fn queue_view(&self, for_holder: bool) -> Vec<QueuedMessage> {
        let entry = |queued: &Queued| QueuedMessage {
            id: queued.id.clone(),
            first_line: first_line(&queued.user_text),
            text: for_holder.then(|| queued.user_text.clone()),
        };
        self.flow.delivery.queue.iter().map(entry).collect()
    }

    /// The chat's view of an ended authoring or pressure session.
    pub(super) fn ended_chat(&self) -> EndedChat {
        EndedChat {
            session: self.view(),
            turns: self.turns(),
        }
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    line.chars().take(FIRST_LINE_CHARS).collect()
}

impl Step {
    fn delta(&mut self, id: &str, delta: ChatDelta) {
        let delta = Box::new(delta);
        self.out.push(if self.rooms {
            Out::SessionDelta(id.to_owned(), delta)
        } else {
            Out::Delta(delta)
        });
    }
}

impl Bridge {
    pub fn subscribe_chat_sessions(&self, f: Box<SessionListener>) {
        guard(&self.session_listeners).push(Arc::from(f));
    }

    pub fn chat_snapshot_of(&self, session: &str) -> Option<ChatSnapshot> {
        let inner = self.lock();
        let session = inner.sessions.get(session)?;
        (session.kind != SessionKind::Summary).then(|| ChatSnapshot {
            session: Some(session.view()),
            turns: session.turns(),
            queue: session.queue_view(true),
            previous: None,
        })
    }
}
