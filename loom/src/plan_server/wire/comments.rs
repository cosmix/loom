//! Comment thread views shared by hosted HTTP and WebSocket responses.
use super::hosted::PersonView;
use serde::{Deserialize, Serialize};

pub use crate::plan_server::collab::comments::records::{
    AnchorPlacement, SuggestionState, ThreadKind, ThreadState,
};

// The database and wire spell these enums identically.
macro_rules! record_wire {
    ($name:ident) => {
        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

record_wire!(AnchorPlacement);
record_wire!(SuggestionState);
record_wire!(ThreadKind);
record_wire!(ThreadState);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Document,
    Anchored,
    PassageRemoved,
    DocumentRemoved,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadView {
    pub id: String,
    pub feature: String,
    pub doc_key: String,
    pub doc_path: String,
    pub kind: ThreadKind,
    pub anchors: Vec<AnchorView>,
    pub placement: Placement,
    pub summary_id: Option<String>,
    pub summary_quote: Option<String>,
    pub state: ThreadState,
    pub resolved_by: Option<PersonView>,
    pub resolved_at: Option<String>,
    pub created_by: PersonView,
    pub created_at: String,
    pub last_activity_at: String,
    pub comments: Vec<CommentView>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorView {
    pub doc_key: String,
    pub doc_path: String,
    pub quote: String,
    pub start: Option<u32>,
    pub end: Option<u32>,
    pub placement: AnchorPlacement,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommentView {
    pub id: String,
    pub author: PersonView,
    pub body: String,
    pub mentions: Vec<String>,
    pub created_at: String,
    pub edited_at: Option<String>,
    pub deleted: bool,
    pub suggestion: Option<SuggestionView>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuggestionView {
    pub id: String,
    pub against_text: String,
    pub replacement: String,
    pub state: SuggestionState,
    pub answered_by: Option<PersonView>,
    pub answered_at: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocCount {
    pub doc_key: String,
    pub doc_path: String,
    pub open: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
// The shared constructor takes a ThreadView by value.
#[allow(clippy::large_enum_variant)]
pub enum CommentsMessage {
    Thread {
        feature: String,
        thread: ThreadView,
    },
    ThreadGone {
        feature: String,
        id: String,
    },
    Counts {
        feature: String,
        docs: Vec<DocCount>,
    },
}

impl CommentsMessage {
    pub fn feature(&self) -> &str {
        match self {
            Self::Thread { feature, .. }
            | Self::ThreadGone { feature, .. }
            | Self::Counts { feature, .. } => feature,
        }
    }
}
