use serde::{Deserialize, Serialize};

use crate::plan_server::hosted::access::FeatureRole;

/// A person's colour: a point in OKLCH, as a hue plus a lightness step and a chroma step. The web
/// theme tokens turn the steps into lightness and chroma values per theme.
///
/// The steps index `presence::colours`' distance table, so deserialising rejects any step or hue
/// outside the ranges the web's `colourSchema` allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawColour")]
pub struct Colour {
    /// Degrees on the OKLCH wheel, 0 to 359.
    pub hue: u16,
    /// Lightness step, 0 (darkest) to 2 (lightest). Absent on the wire means `DEFAULT_L`.
    #[serde(skip_serializing_if = "Colour::is_default_l")]
    pub l: u8,
    /// Chroma step, 0 (lower) to 1 (higher). Absent on the wire means `DEFAULT_C`.
    #[serde(skip_serializing_if = "Colour::is_default_c")]
    pub c: u8,
}

/// The unchecked wire form of a `Colour`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawColour {
    hue: u16,
    #[serde(default = "Colour::default_l")]
    l: u8,
    #[serde(default = "Colour::default_c")]
    c: u8,
}

impl TryFrom<RawColour> for Colour {
    type Error = String;

    fn try_from(raw: RawColour) -> Result<Self, String> {
        if raw.hue > Self::MAX_HUE {
            return Err(format!("colour hue {} is above {}", raw.hue, Self::MAX_HUE));
        }
        if raw.l > Self::MAX_L {
            return Err(format!("colour l {} is above {}", raw.l, Self::MAX_L));
        }
        if raw.c > Self::MAX_C {
            return Err(format!("colour c {} is above {}", raw.c, Self::MAX_C));
        }
        Ok(Self {
            hue: raw.hue,
            l: raw.l,
            c: raw.c,
        })
    }
}

impl Colour {
    pub const MAX_HUE: u16 = 359;
    pub const MAX_L: u8 = 2;
    pub const MAX_C: u8 = 1;
    pub const DEFAULT_L: u8 = 1;
    pub const DEFAULT_C: u8 = 1;

    /// The colour at `hue` with the default lightness and chroma steps.
    pub const fn at_default(hue: u16) -> Self {
        Self {
            hue,
            l: Self::DEFAULT_L,
            c: Self::DEFAULT_C,
        }
    }

    fn default_l() -> u8 {
        Self::DEFAULT_L
    }

    fn default_c() -> u8 {
        Self::DEFAULT_C
    }

    fn is_default_l(l: &u8) -> bool {
        *l == Self::DEFAULT_L
    }

    fn is_default_c(c: &u8) -> bool {
        *c == Self::DEFAULT_C
    }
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

/// A person following the recipient: the id the presence list names them by, and their current
/// display name, empty while they have none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowerView {
    pub person: String,
    pub name: String,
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
    /// Who follows the recipient in `feature`: one entry per person however many tabs follow,
    /// the earliest follow first.
    Following {
        feature: String,
        followers: Vec<FollowerView>,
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
