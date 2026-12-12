//! Before the first step: every open authoring session ends with its closing write, and the
//! queued messages of one that is no room go back to the starter's tabs (section 11, "The
//! dialog").

use std::collections::BTreeSet;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

use super::super::view::{self, StopCause};
use super::step::{Waited, TICK};
use super::RunEnv;
use crate::plan_server::collab::rooms::room_for_session;
use crate::plan_server::wire::chat::{ChatFrame, QueueReturnCause};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::wire::pressure::PressureEnd;
use crate::plan_session::bridge::{BridgeEvent, EndCause, EndMode};
use crate::plan_session::model::SessionState;

const CLOSE_STEP: &str = "close the open chat";
const CHAT_DID_NOT_END: &str = "the open chat did not end within its closing write's bound";

impl RunEnv {
    /// End every authoring session the run's pause returned, all before awaiting any, and wait
    /// for their ends against one deadline. `Paused` denies pending and new permission prompts
    /// and leaves a chat's room open; plan 7 keeps authoring with the starter while the run's
    /// lease lives.
    pub(super) fn close_chat(&self) -> Result<(), PressureEnd> {
        for id in &self.open_chats {
            let sessions = &self.runs.sessions;
            // Asked before the end, which forgets the session's room. A room keeps its own queue
            // (`rooms::restart` requeues it), so returning it too would deliver it twice.
            let room = room_for_session(&self.ctx, id).is_some();
            match sessions.end(id, EndMode::FinalWrite, EndCause::Paused) {
                Ok(texts) if !room => self.return_queue(texts),
                Ok(_) => {}
                Err(error) => tracing::debug!(session = %id, %error, "the chat is already ending"),
            }
        }
        match self.wait_all_ended() {
            Waited::Stopped => {
                let cause = self.run.cause().unwrap_or(StopCause::Server);
                Err(view::stopped(&cause))
            }
            Waited::TimedOut | Waited::Stalled(_) => {
                let reason = CHAT_DID_NOT_END.to_owned();
                Err(view::failed(Some(CLOSE_STEP), reason))
            }
            Waited::Marker | Waited::Ended(_) => Ok(()),
        }
    }

    fn return_queue(&self, texts: Vec<String>) {
        if texts.is_empty() {
            return;
        }
        let frame = PlanMessage::Chat(Box::new(ChatFrame::QueueReturned {
            texts,
            cause: Some(QueueReturnCause::Pressure),
        }));
        self.ctx.hub().send_to_browser(&self.run.browser, &frame);
    }

    fn wait_all_ended(&self) -> Waited {
        let deadline = Instant::now() + self.runs.tools.chat_close;
        let mut open: BTreeSet<&str> = self.open_chats.iter().map(String::as_str).collect();
        loop {
            self.forget_gone(&mut open);
            if open.is_empty() {
                return Waited::Ended(String::new());
            }
            match self.events.recv_timeout(TICK) {
                Ok(BridgeEvent::Ended { id, .. }) => {
                    open.remove(id.as_str());
                }
                Err(RecvTimeoutError::Disconnected) => return Waited::Ended(String::new()),
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            }
            if self.stopping() {
                return Waited::Stopped;
            }
            if Instant::now() >= deadline {
                return Waited::TimedOut;
            }
        }
    }

    /// Drop the sessions the bridge no longer runs: they ended, with or without an event heard.
    fn forget_gone(&self, open: &mut BTreeSet<&str>) {
        let sessions = self.runs.sessions.sessions();
        open.retain(|id| {
            sessions.iter().any(|(found, _, state)| {
                found == id && !matches!(state, SessionState::Ended | SessionState::Failed)
            })
        });
    }
}
