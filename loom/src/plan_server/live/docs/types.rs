use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::author::Author;

/// A run in the LF-normalized live text, measured in UTF-8 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorSpan {
    pub len: usize,
    pub author: Author,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HunkText {
    pub old: Range<usize>,
    pub new: Range<usize>,
    pub removed: String,
    pub inserted: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditBatch {
    pub path: PathBuf,
    pub seq: u64,
    pub author: Author,
    pub hunks: Vec<HunkText>,
    pub before_len: usize,
    pub after_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveAs {
    Saved {
        hash: String,
    },
    Conflict {
        current_text: String,
        current_hash: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameOutcome {
    Applied,
    Refused(Refusal),
    Dropped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub channel: u16,
    pub incarnation: String,
    pub editable: bool,
    /// Full document state as a yrs v1 update.
    pub step2: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub conn: ConnId,
    pub person: PersonId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineBreak {
    Lf,
    CrLf,
    Cr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteReason {
    Pause,
    Interval,
    CtrlS,
    LastClose,
    BeforeTurn,
    BeforeSettle,
    BeforeCommit,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    Written { hash: String },
    Unchanged,
    NotOpen,
    Failed { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveEvent {
    VersionPublished {
        path: PathBuf,
    },
    Written {
        path: PathBuf,
        text: Arc<str>,
        spans: Vec<AuthorSpan>,
        reason: WriteReason,
    },
    BeforeMerge {
        path: PathBuf,
        text: Arc<str>,
        spans: Vec<AuthorSpan>,
    },
    Merged {
        path: PathBuf,
        author: Author,
        text: Arc<str>,
        spans: Vec<AuthorSpan>,
    },
    Removed {
        path: PathBuf,
        last_text: Arc<str>,
        spans: Vec<AuthorSpan>,
    },
    Moved {
        from: PathBuf,
        to: PathBuf,
    },
    TurnStarted {
        turn: String,
        chat: String,
        asker: Option<PersonId>,
        feature: Option<String>,
    },
    TurnEnded {
        turn: String,
        chat: String,
        asker: Option<PersonId>,
        paths: Vec<PathBuf>,
    },
}
