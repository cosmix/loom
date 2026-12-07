//! Browser views of durable room records.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::plan_server::collab::rooms::records::{
    ChatState, MessageState, PromptAnswer, TurnOutcome,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_session::attachments::{Attachment, AttachmentKind};
use crate::plan_session::model::{Item, Turn};

// Use the records' spelling and validation for the same states on the wire.
macro_rules! wire_state {
    ($state:ty) => {
        impl Serialize for $state {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $state {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

wire_state!(ChatState);
wire_state!(MessageState);
wire_state!(PromptAnswer);
wire_state!(TurnOutcome);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatRow {
    pub id: String,
    pub feature: String,
    pub name: String,
    pub offer: Option<String>,
    pub state: ChatState,
    pub people: Vec<PersonView>,
    pub started_by: PersonView,
    pub started_at: String,
    pub last_message_at: Option<String>,
    /// What was said last, for the list's quiet line; absent in a chat nobody has spoken in.
    pub last_message: Option<LastMessage>,
    /// Who ended an ended chat: absent when the chat ended by itself.
    pub ended_by: Option<PersonView>,
    pub ended_at: Option<String>,
}

/// The latest spoken line of a chat: a person's message to the room, or Claude's final reply
/// of its latest turn that has words. Queued, withdrawn and returned messages are not said.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastMessage {
    /// The person who spoke; absent when Claude did.
    pub author: Option<PersonView>,
    pub by_claude: bool,
    /// One line of plain text, cut at 140 characters with `…`. Empty for a message of
    /// attachments only; see `attachment`.
    pub excerpt: String,
    /// The kind of the message's first attachment, so the list can say what was sent when
    /// there are no words.
    pub attachment: Option<AttachmentKind>,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSnapshot {
    pub chat: ChatRow,
    pub messages: Vec<MessageView>,
    pub turns: Vec<TurnView>,
    pub queue: Vec<QueuedView>,
    pub prompts: Vec<PromptView>,
    pub returned: Vec<ReturnedText>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageView {
    pub id: String,
    pub chat: String,
    pub seq: i64,
    pub author: PersonView,
    pub text: String,
    pub attachments: Vec<Attachment>,
    pub to_claude: bool,
    pub note: Option<String>,
    pub state: MessageState,
    pub turn: Option<String>,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnView {
    pub id: String,
    pub turn_key: Option<String>,
    pub asker: PersonView,
    pub message: String,
    pub outcome: TurnOutcome,
    pub stopped_by: Option<PersonView>,
    pub turn: Turn,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueuedView {
    pub id: String,
    pub author: PersonView,
    pub first_line: String,
    pub waiting_for_claude: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptView {
    pub chat: String,
    pub request_id: String,
    pub turn: String,
    pub asker: PersonView,
    pub card: Item,
    pub answer: Option<PromptAnswer>,
    pub answered_by: Option<PersonView>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReturnedText {
    pub person: PersonId,
    pub message: String,
    pub text: String,
}
