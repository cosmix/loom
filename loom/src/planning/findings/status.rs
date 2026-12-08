//! The values of a finding's status and importance metadata.

use serde::Deserialize;

use super::{id_number, text};
use crate::utils::text::single_line;

/// Where a finding stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FindingStatus {
    #[default]
    Open,
    Dropped(String),
    Closed(String),
    Duplicate(String),
}

impl FindingStatus {
    /// The text after the status key.
    pub fn render(&self) -> String {
        match self {
            Self::Open => "open".to_owned(),
            Self::Dropped(why) => match text::reason(why) {
                Some(why) => format!("dropped: {why}"),
                None => "dropped".to_owned(),
            },
            Self::Closed(why) => format!("closed: {}", text::closure(why)),
            Self::Duplicate(id) => format!("duplicate of {}", single_line(id)),
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Open | Self::Dropped(_) => true,
            Self::Closed(why) => !text::closure(why).is_empty(),
            Self::Duplicate(id) => id_number(id, "F-").is_some(),
        }
    }

    pub fn is_open(&self) -> bool {
        *self == Self::Open
    }

    pub(super) fn parse(value: &str) -> Option<Self> {
        match value {
            "open" => Some(Self::Open),
            "dropped" => Some(Self::Dropped(String::new())),
            _ => {
                if let Some(why) = value.strip_prefix("dropped: ") {
                    return text::reason(why).map(Self::Dropped);
                }
                if let Some(why) = value.strip_prefix("closed: ") {
                    let why = text::closure(why);
                    return (!why.is_empty()).then_some(Self::Closed(why));
                }
                let id = value.strip_prefix("duplicate of ")?;
                id_number(id, "F-")?;
                Some(Self::Duplicate(id.to_owned()))
            }
        }
    }

    pub(super) fn parse_legacy(value: &str) -> Option<Self> {
        if let Some(why) = legacy_detail(value, "addressed") {
            let why = text::closure(why);
            return Some(Self::Closed(if why.is_empty() {
                "addressed".into()
            } else {
                why
            }));
        }
        if legacy_detail(value, "unaddressed").is_some() {
            return Some(Self::Open);
        }
        legacy_detail(value, "dismissed")
            .map(|why| Self::Dropped(text::reason(why).unwrap_or_default()))
    }
}

fn legacy_detail<'a>(value: &'a str, status: &str) -> Option<&'a str> {
    let rest = value.strip_prefix(status)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        return Some(rest.trim());
    }
    rest.strip_prefix(':').map(str::trim)
}

/// How much a finding or group matters, ordered from least to most.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Importance {
    Low,
    #[default]
    Normal,
    High,
}

impl Importance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Normal => "normal",
            Self::Low => "low",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "high" => Some(Self::High),
            "normal" => Some(Self::Normal),
            "low" => Some(Self::Low),
            _ => None,
        }
    }
}
