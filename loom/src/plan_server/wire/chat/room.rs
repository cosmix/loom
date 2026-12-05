//! Hosted room updates on the planning WebSocket.

use serde::{Deserialize, Serialize};

use super::views::{ChatRow, MessageView, PromptView, QueuedView, ReturnedText, RoomSnapshot};
use crate::plan_server::collab::rooms::records::MessageState;
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_session::model::ChatDelta;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "room", rename_all = "snake_case")]
pub enum RoomFrame {
    List {
        feature: String,
        chats: Vec<ChatRow>,
    },
    Snapshot(Box<RoomSnapshot>),
    Message(MessageView),
    MessageState {
        chat: String,
        id: String,
        state: MessageState,
    },
    Accepted {
        chat: String,
        client_id: String,
        id: String,
    },
    NotSent {
        chat: String,
        client_id: String,
        reason: String,
    },
    Queue {
        chat: String,
        queue: Vec<QueuedView>,
    },
    People {
        chat: String,
        people: Vec<PersonView>,
    },
    Typing {
        chat: String,
        names: Vec<String>,
        several: bool,
    },
    Turn {
        chat: String,
        delta: ChatDelta,
    },
    Prompt(PromptView),
    Stopped {
        chat: String,
        by: PersonView,
        returned: u32,
    },
    Ended {
        chat: String,
        by: Option<PersonView>,
        cause: String,
    },
    Returned {
        chat: String,
        texts: Vec<ReturnedText>,
    },
}
