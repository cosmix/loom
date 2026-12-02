//! Review findings and how a dispute rules on them.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub severity: String,
    pub file: String,
    pub line: u32,
    pub claim: String,
    pub scenario: Option<String>,
    pub rule: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RulingKind {
    Uphold,
    Dismiss,
    Defer,
}

impl RulingKind {
    /// `dismiss` and `defer` close a finding in the disputing stage; `uphold`
    /// leaves it open.
    pub fn closes(self) -> bool {
        matches!(self, Self::Dismiss | Self::Defer)
    }
}

/// A finding that still blocks completion; `origin_stage` is set for a
/// carried one.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenFinding {
    pub id: String,
    pub origin_stage: Option<String>,
    pub finding: Finding,
}
