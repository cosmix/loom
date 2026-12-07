use serde::{Deserialize, Serialize};

use crate::plan_server::hosted::access::FeatureRole;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colour {
    /// Degrees on the OKLCH wheel, 0 to 359. The web theme tokens supply lightness and chroma.
    pub hue: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Location {
    Page {
        label: String,
    },
    Document {
        path: String,
        editing: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        summary: bool,
        /// The tab shows this document with the chat panel open beside it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chat: Option<ChatRef>,
    },
    Chat {
        id: String,
        name: String,
    },
}

impl Location {
    pub fn page(label: impl Into<String>) -> Self {
        Self::Page {
            label: label.into(),
        }
    }

    pub fn document(path: impl Into<String>, editing: bool) -> Self {
        Self::Document {
            path: path.into(),
            editing,
            summary: false,
            chat: None,
        }
    }

    pub fn chat(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self::Chat {
            id: id.into(),
            name: name.into(),
        }
    }

    /// Whether both name the same page: editing mode and an open chat panel do not matter.
    pub fn same_page(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Document { path, summary, .. },
                Self::Document {
                    path: other_path,
                    summary: other_summary,
                    ..
                },
            ) => path == other_path && summary == other_summary,
            _ => self == other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatRef {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum PresenceCommand {
    Here {
        feature: String,
        location: Location,
        hidden: bool,
        input: bool,
    },
    Leave,
    Anchor {
        id: u16,
        key: String,
    },
    SharePointer {
        on: bool,
    },
    Follow {
        target: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceEntryView {
    pub person: String,
    pub colour: Colour,
    pub location: Location,
    pub away: bool,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    pub role: FeatureRole,
    pub slot: u16,
    pub sharing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away_since_ms: Option<u64>,
    pub claude: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum LivePresenceMessage {
    PresenceList {
        feature: String,
        entries: Vec<PresenceEntryView>,
    },
    Anchors {
        feature: String,
        anchors: Vec<(u16, String)>,
    },
    Following {
        feature: String,
        count: usize,
        names: Vec<String>,
    },
    Follow {
        feature: String,
        target: Option<String>,
    },
    /// The followed person `target` left `feature` for `to_feature`, which the recipient may see.
    FollowMoved {
        feature: String,
        target: String,
        to_feature: String,
    },
}
