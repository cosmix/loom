use std::ops::Range;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{Author, PersonId};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VersionId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditCause {
    Pause,
    Interval,
    LastClose,
    TurnStart { turn: String },
    BeforeMerge,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionKind {
    Edit {
        cause: EditCause,
    },
    ClaudeTurn {
        turn: String,
        chat: String,
        asker: Option<PersonId>,
    },
    Settle {
        by: PersonId,
        settled: bool,
    },
    Restore {
        by: PersonId,
        from: VersionId,
        block: Option<Range<usize>>,
    },
    RepositoryChange,
}

#[derive(Clone, Debug, PartialEq, Eq, Copy)]
pub enum KindFilter {
    Edit,
    ClaudeTurn,
    Settle,
    Restore,
    RepositoryChange,
    Commit,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Page {
    pub before: Option<VersionId>,
    pub kind: Option<KindFilter>,
    pub person: Option<PersonId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Copy)]
pub enum CreditRole {
    Contributor,
    Asker,
    Restorer,
    Settler,
    Suggester,
    Accepter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credit {
    pub role: CreditRole,
    pub author: Author,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitInfo {
    pub author: String,
    pub short_id: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRow {
    pub id: VersionId,
    pub kind: VersionKind,
    pub group: VersionId,
    pub path: PathBuf,
    pub made_at: u64,
    pub people: Vec<Credit>,
    pub added: u32,
    pub removed: u32,
    pub commit: Option<CommitInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Version(VersionId),
    Current,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub before: String,
    pub after: String,
    pub passages: Vec<Passage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub before: Range<usize>,
    pub after: Range<usize>,
    pub block: usize,
    pub author: Option<Author>,
    pub git_author: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockRef {
    pub to: Side,
    pub before: Range<usize>,
    pub after: Range<usize>,
}
