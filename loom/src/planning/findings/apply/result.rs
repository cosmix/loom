//! The JSON a sort session writes.

use serde::Deserialize;

use crate::planning::findings::Importance;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortResult {
    #[serde(default)]
    pub groups: Vec<SortGroup>,
    #[serde(default)]
    pub entries: Vec<SortDecision>,
}

/// A group the sort retitles (`G-<n>`) or proposes (`new-<k>`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortGroup {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
    pub importance: Option<Importance>,
}

/// What the sort decided about one entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortDecision {
    pub id: String,
    pub group: Option<String>,
    pub importance: Option<Importance>,
    pub duplicate_of: Option<String>,
    pub note: Option<String>,
    pub close: Option<SortClosure>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortClosure {
    pub reason: String,
    pub citation: Citation,
}

/// What a closure rests on, in a form the server can check.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Citation {
    Path(PathCitation),
    Plan(PlanCitation),
    Gone(GoneCitation),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathCitation {
    pub path: String,
    pub line: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanCitation {
    pub plan: String,
    pub stage: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoneCitation {
    pub gone: String,
}
