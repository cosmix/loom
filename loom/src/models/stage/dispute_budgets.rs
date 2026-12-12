//! Per-kind dispute budgets (DESIGN D15): each kind of dispute a stage files
//! draws on its own counter, and a stage may file at most
//! [`MAX_DISPUTES_PER_KIND`] of each. An exhausted budget escalates the stage
//! to `NeedsHumanReview` instead of filing.
//!
//! The filed counters only ever grow: the stale-verdict guard compares them.
//! Approving a review releases the budgets by moving [`ApprovalBaseline`], and
//! every budget test reads [`spent`], the filings since the last approval.

use serde::{Deserialize, Serialize};

use super::Stage;
use crate::models::dispute::{CriterionField, DisputeKind};

/// Disputes of one kind a single stage may file before further ones are
/// refused.
pub const MAX_DISPUTES_PER_KIND: u32 = 3;

/// The counts a stage had when its review was last approved; each budget is
/// charged only for what came after.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalBaseline {
    #[serde(default)]
    pub criterion: u32,
    #[serde(default)]
    pub findings: u32,
    #[serde(default)]
    pub contract: u32,
    #[serde(default)]
    pub integrity: u32,
    #[serde(default)]
    pub impact: u32,
    #[serde(default)]
    pub freeze_refusal: u32,
    /// Amendments charged to the stage, against the amendment cap.
    #[serde(default)]
    pub amendments: u32,
}

/// The adjudication counters a stage keeps beside `dispute_count`: rounds
/// of evidence answered, amendments applied, and the plan v2 disputes filed
/// per kind. Flattened into `Stage`, so each stays a top-level key of the
/// stage file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisputeTally {
    /// Durable request receipts, committed atomically with the dispute budget.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub request_receipts: std::collections::BTreeMap<String, u32>,
    /// Number of evidence-loop rounds (NeedsMoreEvidence -> Executing -> NeedsAdjudication).
    #[serde(default)]
    pub evidence_rounds: u32,
    /// Number of accepted plan amendments applied for this stage.
    #[serde(default)]
    pub amendments_applied: u32,
    /// Plan v2 findings, contract, integrity, impact-test and freeze-refusal
    /// disputes filed, each capped by `dispute_budgets`.
    #[serde(default)]
    pub finding_disputes: u32,
    #[serde(default)]
    pub contract_disputes: u32,
    #[serde(default)]
    pub integrity_disputes: u32,
    #[serde(default)]
    pub impact_disputes: u32,
    #[serde(default)]
    pub freeze_refusal_disputes: u32,
    /// Where the last approval left each budget.
    #[serde(default)]
    pub approved: ApprovalBaseline,
}

impl Stage {
    /// Maximum number of criterion disputes a stage may file before further
    /// dispute requests are refused. See `dispute_budget_exhausted`.
    pub fn max_disputes_per_stage(&self) -> u32 {
        MAX_DISPUTES_PER_KIND
    }

    /// Criterion disputes charged against the budget: [`spent`] for that kind.
    pub fn criterion_disputes_spent(&self) -> u32 {
        let kind = DisputeKind::criterion(CriterionField::default(), Vec::new());
        spent(self, &kind)
    }

    /// True when [`Stage::criterion_disputes_spent`] has reached
    /// `max_disputes_per_stage`.
    pub fn dispute_budget_exhausted(&self) -> bool {
        self.criterion_disputes_spent() >= self.max_disputes_per_stage()
    }
}

/// Disputes of `kind`'s kind the stage has filed.
pub fn filed(stage: &Stage, kind: &DisputeKind) -> u32 {
    match kind {
        DisputeKind::Criterion { .. } => stage.dispute_count,
        DisputeKind::Findings { .. } => stage.tally.finding_disputes,
        DisputeKind::Contract { .. } => stage.tally.contract_disputes,
        DisputeKind::Integrity { .. } => stage.tally.integrity_disputes,
        DisputeKind::ImpactTests { .. } => stage.tally.impact_disputes,
        DisputeKind::FreezeRefusal { .. } => stage.tally.freeze_refusal_disputes,
    }
}

/// Disputes of every kind the stage has filed. Each filing spends exactly one
/// counter, so while the stage adjudicates this is the one-based number of
/// its latest dispute; `dispute_count` alone counts criterion disputes
/// only and stays 0 for a plan v2 stage's other kinds.
pub fn filed_total(stage: &Stage) -> u32 {
    [
        stage.dispute_count,
        stage.tally.finding_disputes,
        stage.tally.contract_disputes,
        stage.tally.integrity_disputes,
        stage.tally.impact_disputes,
        stage.tally.freeze_refusal_disputes,
    ]
    .into_iter()
    .fold(0, u32::saturating_add)
}

/// Disputes of `kind`'s kind filed since the last approval.
pub fn spent(stage: &Stage, kind: &DisputeKind) -> u32 {
    let approved = &stage.tally.approved;
    let baseline = match kind {
        DisputeKind::Criterion { .. } => approved.criterion,
        DisputeKind::Findings { .. } => approved.findings,
        DisputeKind::Contract { .. } => approved.contract,
        DisputeKind::Integrity { .. } => approved.integrity,
        DisputeKind::ImpactTests { .. } => approved.impact,
        DisputeKind::FreezeRefusal { .. } => approved.freeze_refusal,
    };
    filed(stage, kind).saturating_sub(baseline)
}

/// True when [`MAX_DISPUTES_PER_KIND`] disputes of `kind`'s kind are
/// [`spent`].
pub fn exhausted(stage: &Stage, kind: &DisputeKind) -> bool {
    spent(stage, kind) >= MAX_DISPUTES_PER_KIND
}

/// Release every budget: each kind's baseline becomes what the stage has filed,
/// and the amendment baseline becomes `amendments_charged`. No filed counter
/// changes.
pub fn record_approval(stage: &mut Stage, amendments_charged: u32) {
    stage.tally.approved = ApprovalBaseline {
        criterion: stage.dispute_count,
        findings: stage.tally.finding_disputes,
        contract: stage.tally.contract_disputes,
        integrity: stage.tally.integrity_disputes,
        impact: stage.tally.impact_disputes,
        freeze_refusal: stage.tally.freeze_refusal_disputes,
        amendments: amendments_charged,
    };
}

/// Count one more dispute of `kind`'s kind against the stage.
pub fn spend(stage: &mut Stage, kind: &DisputeKind) {
    let counter = match kind {
        DisputeKind::Criterion { .. } => &mut stage.dispute_count,
        DisputeKind::Findings { .. } => &mut stage.tally.finding_disputes,
        DisputeKind::Contract { .. } => &mut stage.tally.contract_disputes,
        DisputeKind::Integrity { .. } => &mut stage.tally.integrity_disputes,
        DisputeKind::ImpactTests { .. } => &mut stage.tally.impact_disputes,
        DisputeKind::FreezeRefusal { .. } => &mut stage.tally.freeze_refusal_disputes,
    };
    *counter = counter.saturating_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract() -> DisputeKind {
        DisputeKind::Contract {
            contract_ids: vec!["rejects-x".to_string()],
            replacements: Vec::new(),
        }
    }

    #[test]
    fn each_kind_spends_only_its_own_budget() {
        let mut stage = Stage::default();
        for _ in 0..MAX_DISPUTES_PER_KIND {
            assert!(!exhausted(&stage, &contract()));
            spend(&mut stage, &contract());
        }
        assert!(exhausted(&stage, &contract()));
        assert_eq!(stage.tally.contract_disputes, MAX_DISPUTES_PER_KIND);
        let criterion = DisputeKind::criterion(CriterionField::Acceptance, vec![0]);
        assert!(!exhausted(&stage, &criterion));
        assert!(!stage.dispute_budget_exhausted());
        assert_eq!(
            (stage.tally.finding_disputes, stage.tally.integrity_disputes),
            (0, 0)
        );
    }

    #[test]
    fn a_freeze_refusal_spends_its_own_counter() {
        let mut stage = Stage::default();
        let refusal = DisputeKind::FreezeRefusal {
            problems: vec!["x".to_string()],
        };
        spend(&mut stage, &refusal);
        assert_eq!(filed(&stage, &refusal), 1);
        assert_eq!(stage.tally.freeze_refusal_disputes, 1);
        assert_eq!((stage.dispute_count, stage.tally.contract_disputes), (0, 0));
    }

    #[test]
    fn a_criterion_dispute_spends_the_dispute_count() {
        let mut stage = Stage::default();
        spend(
            &mut stage,
            &DisputeKind::criterion(CriterionField::Acceptance, vec![1]),
        );
        assert_eq!(stage.dispute_count, 1);
    }

    #[test]
    fn every_criterion_field_spends_the_criterion_budget() {
        let mut stage = Stage::default();
        for field in [
            CriterionField::Acceptance,
            CriterionField::Wiring,
            CriterionField::WiringTests,
            CriterionField::Artifacts,
            CriterionField::Reachable,
        ] {
            spend(&mut stage, &DisputeKind::criterion(field, vec![0]));
        }
        assert_eq!(stage.dispute_count, 5);
        assert_eq!(stage.tally, DisputeTally::default());
    }

    fn every_kind() -> [DisputeKind; 6] {
        [
            DisputeKind::criterion(CriterionField::Acceptance, vec![0]),
            DisputeKind::Findings {
                finding_ids: Vec::new(),
                evidence: Vec::new(),
            },
            contract(),
            DisputeKind::Integrity {
                event_ids: Vec::new(),
                evidence: Vec::new(),
            },
            DisputeKind::ImpactTests {
                test_ids: Vec::new(),
                evidence: Vec::new(),
            },
            DisputeKind::FreezeRefusal {
                problems: Vec::new(),
            },
        ]
    }

    #[test]
    fn approval_releases_each_kind_once_and_keeps_the_filed_counts() {
        let mut stage = Stage::default();
        for kind in every_kind() {
            for _ in 0..MAX_DISPUTES_PER_KIND {
                spend(&mut stage, &kind);
            }
        }
        record_approval(&mut stage, 2);
        assert_eq!(stage.tally.approved.amendments, 2);
        assert!(!stage.dispute_budget_exhausted());
        for kind in every_kind() {
            assert!(!exhausted(&stage, &kind), "{}", kind.name());
            assert_eq!(filed(&stage, &kind), MAX_DISPUTES_PER_KIND);
            for _ in 0..MAX_DISPUTES_PER_KIND {
                assert!(!exhausted(&stage, &kind), "{}", kind.name());
                spend(&mut stage, &kind);
            }
            assert!(exhausted(&stage, &kind), "{}", kind.name());
        }
    }

    #[test]
    fn spent_saturates_when_a_baseline_exceeds_the_count() {
        let mut stage = Stage::default();
        stage.tally.approved.contract = 2;
        assert_eq!(spent(&stage, &contract()), 0);
    }

    /// `#[serde(flatten)]` must keep each tally counter a top-level key of the
    /// stage file's YAML frontmatter (the same `crate::yaml::to_string` call
    /// `serialize_stage_to_markdown` uses), not nested under a `tally:` map —
    /// existing stage files on disk have no such wrapper key.
    #[test]
    fn tally_keys_stay_top_level_in_the_stage_file() {
        let stage = Stage {
            tally: DisputeTally {
                evidence_rounds: 2,
                finding_disputes: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        let yaml = crate::yaml::to_string(&stage).expect("stage serializes");
        assert!(
            yaml.lines().any(|l| l == "finding_disputes: 1"),
            "finding_disputes must be a top-level key:\n{yaml}",
        );
        assert!(
            yaml.lines().any(|l| l == "evidence_rounds: 2"),
            "evidence_rounds must be a top-level key:\n{yaml}",
        );

        let reloaded: Stage = crate::yaml::from_str(&yaml).expect("stage deserializes");
        assert_eq!(reloaded.tally, stage.tally);
    }
}
