//! Test-integrity events: what a stage's changes did to the tests it found.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntegrityEvent {
    /// `TI-decl-<lang>`, `TI-assert-<lang>`, `TI-edit-<path>` or `TI-ratchet-<path>`.
    pub id: String,
    pub kind: EventKind,
    pub language: Option<String>,
    pub path: Option<String>,
    /// Count events: the language's total at base.
    pub base: Option<u64>,
    /// Count events: the language's total now.
    pub current: Option<u64>,
    /// Edit and ratchet events: the file's sha256 hex now, `None` once deleted.
    /// An edit event whose statements partly moved into other files pins the
    /// sha256 of the file's and those files' hashes (`edits::pinned_sha256`).
    pub current_sha256: Option<String>,
    /// Edit events: the lost assertion statements. A string literal inside one
    /// can hold line breaks; a renderer that prints one entry per line applies
    /// `single_line` to it.
    pub detail: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    DeclTotal,
    AssertTotal,
    AssertionEdit,
    Ratchet,
}
