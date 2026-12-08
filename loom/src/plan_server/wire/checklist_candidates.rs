//! Open high-importance groups and ungrouped findings offered as follow-ups.

use serde::{Deserialize, Serialize};

use crate::plan_server::wire::trace::ImportanceView;
use crate::planning::project::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateKind {
    Group,
    Finding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateView {
    pub id: String,
    pub kind: CandidateKind,
    pub title: String,
    /// Number of open findings represented by this candidate.
    pub count: u32,
    pub importance: ImportanceView,
}

pub(super) fn ledger_candidates(project: &Project, feature: &str) -> Vec<CandidateView> {
    let Some(feature) = project.feature(feature) else {
        return Vec::new();
    };
    let trace = &feature.trace;
    let groups = trace.attention_groups().map(|found| CandidateView {
        id: found.group.id.clone(),
        kind: CandidateKind::Group,
        title: found.group.title.clone(),
        count: found.open_count,
        importance: found.group.importance.into(),
    });
    let findings = trace.attention_findings().map(|found| CandidateView {
        id: found.finding.id.clone(),
        kind: CandidateKind::Finding,
        title: found.finding.title.clone(),
        count: 1,
        importance: found.finding.importance.into(),
    });
    groups.chain(findings).collect()
}

#[cfg(test)]
#[path = "checklist_candidates_tests.rs"]
mod tests;
