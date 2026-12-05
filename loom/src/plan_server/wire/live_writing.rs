use std::time::{SystemTime, UNIX_EPOCH};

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
    /// Another person's offline draft merged into the passage. `merged_at_ms` is Unix
    /// milliseconds taken right after the merge emitted `BeforeMerge`, so
    /// `/api/history/compare?from=before_merge:<merged_at_ms>` finds the version before it.
    OthersChanged {
        merged_at_ms: u64,
    },
    /// A repository or other outside change merged into the passage while people were editing;
    /// `merged_at_ms` is taken like `OthersChanged`'s.
    RepositoryChanged {
        merged_at_ms: u64,
    },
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

/// The current time as Unix milliseconds, for a `merged_at_ms` taken right after a merge emitted
/// `BeforeMerge`: that version is stamped when the event fires, so it is at or before this.
pub fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
