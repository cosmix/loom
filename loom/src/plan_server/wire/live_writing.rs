use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum WritingMessage {
    Status {
        path: String,
        status: WriteStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// `range` is in UTF-16 code units of the live LF text; absent for a removed file.
    Notice {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<NoticeRange>,
        notice: NoticeKind,
    },
    Flash {
        path: String,
        range: NoticeRange,
        ms: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteStatus {
    Saved,
    Saving,
    CantWrite,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NoticeKind {
    ClaudeChanged {
        turn: String,
    },
    OthersChanged,
    Removed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved_to: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum WritingCommand {
    WriteNow { path: String },
}
