//! What a criterion dispute names: the list it indexes and, for an
//! integration-verify stage's aggregated wiring re-verification, the
//! completed stage that owns that list.

use serde::{Deserialize, Serialize};

use crate::models::stage::Stage;
use crate::plan::amendment::AmendmentField;

/// Which list of a stage a criterion dispute contests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CriterionField {
    /// `acceptance`: the stage's acceptance criteria.
    #[default]
    Acceptance,
    /// `wiring`: the stage's wiring checks.
    Wiring,
    /// `wiring_tests`: the stage's wiring tests.
    WiringTests,
    /// `artifacts`: the stage's artifact patterns.
    Artifacts,
    /// `reachable`: the stage's reachable entries (plan version 2).
    Reachable,
}

impl CriterionField {
    /// The lists whose goal-backward gaps carry an `[<label> n]` address, in the
    /// order a block refusal names them.
    pub const GOAL_GAP_FIELDS: [CriterionField; 4] = [
        CriterionField::Artifacts,
        CriterionField::Wiring,
        CriterionField::WiringTests,
        CriterionField::Reachable,
    ];

    /// The CLI and serde spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            CriterionField::Acceptance => "acceptance",
            CriterionField::Wiring => "wiring",
            CriterionField::WiringTests => "wiring-tests",
            CriterionField::Artifacts => "artifacts",
            CriterionField::Reachable => "reachable",
        }
    }

    /// The label `loom stage complete` prints as `[<label> n]`.
    pub fn gap_label(self) -> &'static str {
        match self {
            CriterionField::Acceptance => "criterion",
            CriterionField::Wiring => "wiring",
            CriterionField::WiringTests => "wiring_tests",
            CriterionField::Artifacts => "artifact",
            CriterionField::Reachable => "reachable",
        }
    }

    /// The plan-amendment field that mutates this list.
    pub fn amendment_field(self) -> AmendmentField {
        match self {
            CriterionField::Acceptance => AmendmentField::Acceptance,
            CriterionField::Wiring => AmendmentField::Wiring,
            CriterionField::WiringTests => AmendmentField::WiringTests,
            CriterionField::Artifacts => AmendmentField::Artifacts,
            CriterionField::Reachable => AmendmentField::Reachable,
        }
    }

    /// The length of this list in `stage`.
    pub fn entries_in(self, stage: &Stage) -> usize {
        match self {
            CriterionField::Acceptance => stage.acceptance.len(),
            CriterionField::Wiring => stage.wiring.len(),
            CriterionField::WiringTests => stage.wiring_tests.len(),
            CriterionField::Artifacts => stage.artifacts.len(),
            CriterionField::Reachable => stage.reachable.len(),
        }
    }
}

/// The disputed entries of one owner stage: indices into its list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerEntries {
    pub stage: String,
    pub criterion_indices: Vec<usize>,
}

/// The entries one `loom stage dispute-criteria` filing names: indices into
/// `field`'s list of `owner_stage`, or of the filing stage when that is `None`,
/// and the entries of any further owners in `more_owners`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriterionTarget {
    pub field: CriterionField,
    pub criterion_indices: Vec<usize>,
    pub owner_stage: Option<String>,
    pub more_owners: Vec<OwnerEntries>,
}

impl CriterionTarget {
    /// Every owner stage the filing names, `owner_stage` first; empty for a
    /// dispute over the filing stage's own list.
    pub fn owners(&self) -> Vec<OwnerEntries> {
        owner_list(
            self.owner_stage.as_deref(),
            &self.criterion_indices,
            &self.more_owners,
        )
    }

    /// Entries of the filing stage's own `field` list.
    pub fn own(field: CriterionField, criterion_indices: Vec<usize>) -> Self {
        Self {
            field,
            criterion_indices,
            owner_stage: None,
            more_owners: Vec::new(),
        }
    }
}

impl super::DisputeKind {
    /// [`CriterionTarget::owners`] of a criterion dispute; empty for any other
    /// kind.
    pub fn owners(&self) -> Vec<OwnerEntries> {
        match self {
            Self::Criterion {
                criterion_indices,
                owner_stage,
                more_owners,
                ..
            } => owner_list(owner_stage.as_deref(), criterion_indices, more_owners),
            _ => Vec::new(),
        }
    }
}

fn owner_list(
    owner_stage: Option<&str>,
    criterion_indices: &[usize],
    more_owners: &[OwnerEntries],
) -> Vec<OwnerEntries> {
    let first = owner_stage.map(|stage| OwnerEntries {
        stage: stage.to_string(),
        criterion_indices: criterion_indices.to_vec(),
    });
    first
        .into_iter()
        .chain(more_owners.iter().cloned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::schema::ReachableCheck;

    fn reachable_check(symbol: &str) -> ReachableCheck {
        ReachableCheck {
            symbol: symbol.to_string(),
            from: "main".to_string(),
            min_confidence: None,
            description: "reached from the entry point".to_string(),
        }
    }

    #[test]
    fn reachable_serializes_as_its_name_and_counts_its_entries() {
        let json = serde_json::to_string(&CriterionField::Reachable).unwrap();
        assert_eq!(json, "\"reachable\"");

        let stage = Stage {
            reachable: vec![reachable_check("a"), reachable_check("b")],
            ..Stage::default()
        };
        assert_eq!(CriterionField::Reachable.entries_in(&stage), 2);
    }
}
