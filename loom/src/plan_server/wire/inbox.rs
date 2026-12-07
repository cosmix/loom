//! Personal inbox items and direct WebSocket updates.

use serde::{Deserialize, Serialize};

use super::hosted::PersonView;
use crate::plan_server::hosted::identity::PersonId;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InboxItem {
    pub key: String,
    pub feature: Option<String>,
    pub kind: ItemKind,
    pub actor: Option<PersonId>,
    pub place: Place,
    pub count: u32,
    pub excerpt: String,
    pub at: String,
    pub unread: bool,
    pub waiting: Option<WaitState>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Mention,
    Reply,
    ReviewRequest,
    ReviewAnswer,
    UnrequestedAnswer,
    RoleChange,
    LevelChange,
    Prompt,
}

impl ItemKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Mention => "mention",
            Self::Reply => "reply",
            Self::ReviewRequest => "review_request",
            Self::ReviewAnswer => "review_answer",
            Self::UnrequestedAnswer => "unrequested_answer",
            Self::RoleChange => "role_change",
            Self::LevelChange => "level_change",
            Self::Prompt => "prompt",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Place {
    Thread { doc_path: String, thread: String },
    Chat { chat: String, message: String },
    ReviewPanel { doc_path: String },
    Room { chat: String, request: String },
    Feature,
    People,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "WaitStateWire", into = "WaitStateWire")]
pub enum WaitState {
    Waiting,
    Answered,
    Withdrawn,
    AnsweredBy(PersonId),
    TurnStopped(PersonId),
    TurnEnded,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum WaitStateWire {
    Waiting,
    Answered,
    Withdrawn,
    AnsweredBy { person: PersonId },
    TurnStopped { person: PersonId },
    TurnEnded,
}

impl From<WaitStateWire> for WaitState {
    fn from(value: WaitStateWire) -> Self {
        match value {
            WaitStateWire::Waiting => Self::Waiting,
            WaitStateWire::Answered => Self::Answered,
            WaitStateWire::Withdrawn => Self::Withdrawn,
            WaitStateWire::AnsweredBy { person } => Self::AnsweredBy(person),
            WaitStateWire::TurnStopped { person } => Self::TurnStopped(person),
            WaitStateWire::TurnEnded => Self::TurnEnded,
        }
    }
}

impl From<WaitState> for WaitStateWire {
    fn from(value: WaitState) -> Self {
        match value {
            WaitState::Waiting => Self::Waiting,
            WaitState::Answered => Self::Answered,
            WaitState::Withdrawn => Self::Withdrawn,
            WaitState::AnsweredBy(person) => Self::AnsweredBy { person },
            WaitState::TurnStopped(person) => Self::TurnStopped { person },
            WaitState::TurnEnded => Self::TurnEnded,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InboxItemView {
    #[serde(flatten)]
    pub item: InboxItem,
    pub actor_view: Option<PersonView>,
    pub feature_name: Option<String>,
    pub place_label: String,
    pub waiting_name: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum InboxMessage {
    Summary {
        unread: u32,
        waiting: Vec<InboxItemView>,
        per_feature: Vec<FeatureCount>,
        chat_mentions: Vec<ChatMention>,
    },
    Changed {
        feature: String,
    },
}

/// What the badge and the "your turn" pill show. Features without a name (standalone documents)
/// have no count.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InboxSummary {
    pub unread: u32,
    pub waiting: Vec<InboxItemView>,
    pub per_feature: Vec<FeatureCount>,
    pub chat_mentions: Vec<ChatMention>,
}

impl From<InboxSummary> for InboxMessage {
    fn from(summary: InboxSummary) -> Self {
        Self::Summary {
            unread: summary.unread,
            waiting: summary.waiting,
            per_feature: summary.per_feature,
            chat_mentions: summary.chat_mentions,
        }
    }
}

/// The `GET /api/inbox` answer: the newest items, how many there are, and the server's summary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InboxView {
    pub items: Vec<InboxItemView>,
    pub total: u32,
    pub summary: InboxSummary,
    pub read_period_days: u64,
}

/// A person's unread mentions in one chat: how many, who wrote them (display names, oldest
/// first) and when the newest arrived.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChatMention {
    pub feature: String,
    pub chat: String,
    pub title: String,
    pub count: u32,
    pub authors: Vec<String>,
    pub at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FeatureCount {
    pub feature: String,
    pub unread: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::wire::message::PlanMessage;
    use serde_json::json;

    #[test]
    fn test_round_trip_flat_inbox_summary() {
        let frame = json!({
            "type": "inbox", "event": "summary", "unread": 1,
            "waiting": [{
                "key": "prompt:p", "feature": "f", "kind": "prompt", "actor": null,
                "place": {"kind": "room", "chat": "c", "request": "p"}, "count": 1,
                "excerpt": "Bash", "at": "2026-12-05T10:00:00Z", "unread": true,
                "waiting": {"kind": "waiting"}, "actor_view": null, "feature_name": null,
                "place_label": "Chat", "waiting_name": null
            }],
            "per_feature": [{"feature": "f", "unread": 1}],
            "chat_mentions": [{
                "feature": "f", "chat": "c", "title": "Chat", "count": 2,
                "authors": ["Ada", "Bo"], "at": "2026-12-05T10:00:00Z"
            }]
        });
        let message = serde_json::from_value::<PlanMessage>(frame.clone()).unwrap();
        assert_eq!(serde_json::to_value(message).unwrap(), frame);
    }

    #[test]
    fn test_round_trip_wait_states_with_a_person() {
        let person = PersonId("ada".into());
        for (state, kind) in [
            (WaitState::AnsweredBy(person.clone()), "answered_by"),
            (WaitState::TurnStopped(person), "turn_stopped"),
        ] {
            let wire = json!({"kind": kind, "person": "ada"});
            assert_eq!(serde_json::to_value(&state).unwrap(), wire);
            assert_eq!(serde_json::from_value::<WaitState>(wire).unwrap(), state);
        }
    }
}
