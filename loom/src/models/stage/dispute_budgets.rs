//! Each kind has its own budget. Agent filings also share a stage budget.
//! The daemon's freeze refusals draw only on their own budget.
//!
//! The filed counters only ever grow: the stale-verdict guard compares them.
//! Approving a review releases the budgets by moving [`ApprovalBaseline`], and
//! every budget test reads [`spent`], the filings since the last approval.

use serde::{Deserialize, Serialize};

use super::Stage;
use crate::models::dispute::{CriterionField, DisputeKind};

/// Disputes allowed per kind since approval.
pub const MAX_DISPUTES_PER_KIND: u32 = 3;

/// Agent-filed disputes allowed across all kinds since approval.
pub const MAX_DISPUTES_PER_STAGE: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exhaustion {
    Kind { spent: u32 },
    Stage { spent: u32 },
}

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
    /// Criterion disputes charged against the budget: [`spent`] for that kind.
    pub fn criterion_disputes_spent(&self) -> u32 {
        spent(self, &criterion())
    }

    /// True when either budget prevents another criterion dispute.
    pub fn dispute_budget_exhausted(&self) -> bool {
        criterion_exhaustion(self).is_some()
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

/// One-based number of the latest filing, including freeze refusals and
/// filings before approval. `dispute_count` alone counts only criteria.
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

fn criterion() -> DisputeKind {
    DisputeKind::criterion(CriterionField::default(), Vec::new())
}

fn agent_kinds() -> [DisputeKind; 5] {
    [
        criterion(),
        DisputeKind::Findings {
            finding_ids: Vec::new(),
            evidence: Vec::new(),
        },
        DisputeKind::Contract {
            contract_ids: Vec::new(),
            replacements: Vec::new(),
        },
        DisputeKind::Integrity {
            event_ids: Vec::new(),
            evidence: Vec::new(),
        },
        DisputeKind::ImpactTests {
            test_ids: Vec::new(),
            evidence: Vec::new(),
        },
    ]
}

/// Agent filings charged since the last approval.
pub fn spent_total(stage: &Stage) -> u32 {
    agent_kinds()
        .iter()
        .map(|kind| spent(stage, kind))
        .fold(0, u32::saturating_add)
}

/// Prefer the kind's own limit when both limits apply.
pub fn exhaustion(stage: &Stage, kind: &DisputeKind) -> Option<Exhaustion> {
    let spent = spent(stage, kind);
    if spent >= MAX_DISPUTES_PER_KIND {
        return Some(Exhaustion::Kind { spent });
    }
    if matches!(kind, DisputeKind::FreezeRefusal { .. }) {
        return None;
    }
    let spent = spent_total(stage);
    (spent >= MAX_DISPUTES_PER_STAGE).then_some(Exhaustion::Stage { spent })
}

pub fn criterion_exhaustion(stage: &Stage) -> Option<Exhaustion> {
    exhaustion(stage, &criterion())
}

pub fn exhausted(stage: &Stage, kind: &DisputeKind) -> bool {
    exhaustion(stage, kind).is_some()
}

pub fn dispute_budget_line(stage: &Stage, kind: &DisputeKind) -> String {
    format!(
        "Dispute budget: {} of {MAX_DISPUTES_PER_STAGE} agent-filed disputes used for this stage, \
         {} of {MAX_DISPUTES_PER_KIND} {} disputes; a filing past either limit parks the stage \
         for an operator.",
        spent_total(stage),
        spent(stage, kind),
        kind.name()
    )
}

pub(crate) fn stage_budget_messages(id: &str, spent: u32) -> (String, String) {
    let max = MAX_DISPUTES_PER_STAGE;
    let reason = format!(
        "Dispute budget exhausted ({spent} of {max} agent-filed disputes across all kinds); \
         decide with loom stage human-review {id} (approve releases every dispute budget)"
    );
    let refusal = format!(
        "Dispute budget exhausted ({spent} agent-filed disputes across all kinds; max is {max} per stage)."
    );
    (reason, refusal)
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

    const KIND_LIMIT: Option<Exhaustion> = Some(Exhaustion::Kind { spent: 3 });

    #[test]
    fn a_spent_kind_leaves_other_kinds_available() {
        let mut stage = Stage::default();
        let [criterion, _, contract, _, _] = agent_kinds();
        for _ in 0..MAX_DISPUTES_PER_KIND {
            assert!(!exhausted(&stage, &contract));
            spend(&mut stage, &contract);
        }
        assert_eq!(exhaustion(&stage, &contract), KIND_LIMIT);
        assert_eq!(stage.tally.contract_disputes, MAX_DISPUTES_PER_KIND);
        assert!(!exhausted(&stage, &criterion));
        assert!(!stage.dispute_budget_exhausted());
        assert_eq!(
            (stage.tally.finding_disputes, stage.tally.integrity_disputes),
            (0, 0)
        );
    }

    #[test]
    fn only_agent_filings_share_the_stage_budget() {
        let mut stage = Stage::default();
        let [criterion, findings, contract, _, impact] = agent_kinds();
        let refusal = DisputeKind::FreezeRefusal { problems: vec![] };
        spend(&mut stage, &refusal);
        assert_eq!(filed(&stage, &refusal), 1);
        assert_eq!(stage.tally.freeze_refusal_disputes, 1);
        assert_eq!((stage.dispute_count, stage.tally.contract_disputes), (0, 0));
        for kind in [&criterion, &findings, &contract, &criterion, &findings] {
            spend(&mut stage, kind);
        }
        assert_eq!(stage.dispute_count, 2);
        assert!(!exhausted(&stage, &impact));
        let mut five = stage.clone();
        spend(&mut five, &refusal);
        spend(&mut five, &refusal);
        assert_eq!(spent_total(&five), 5);
        assert!(!exhausted(&five, &impact));
        assert!(!five.dispute_budget_exhausted());

        spend(&mut stage, &contract);
        let stage_limit = Some(Exhaustion::Stage { spent: 6 });
        for kind in agent_kinds() {
            assert_eq!(exhaustion(&stage, &kind), stage_limit);
        }
        assert!(stage.dispute_budget_exhausted());
        assert!(!exhausted(&stage, &refusal));
        spend(&mut stage, &refusal);
        spend(&mut stage, &refusal);
        assert_eq!(exhaustion(&stage, &refusal), KIND_LIMIT);
        record_approval(&mut stage, 0);
        assert_eq!(filed_total(&stage), 9);
        assert_eq!(spent_total(&stage), 0);
        assert!(!stage.dispute_budget_exhausted());
        assert!(!exhausted(&stage, &refusal));
    }

    #[test]
    fn budget_texts_report_actual_spending_even_above_the_cap() {
        let mut stage = Stage::default();
        let [_, _, _, _, impact] = agent_kinds();
        stage.tally.finding_disputes = 2;
        stage.tally.integrity_disputes = 3;
        stage.tally.impact_disputes = 4;
        stage.tally.approved.impact = 2;
        let Some(Exhaustion::Stage { spent }) = exhaustion(&stage, &impact) else {
            panic!("expected stage exhaustion");
        };
        let (reason, refusal) = stage_budget_messages("build", spent);
        let review = "Dispute budget exhausted (7 of 6 agent-filed disputes across all kinds); \
                      decide with loom stage human-review build (approve releases every dispute budget)";
        let message = "Dispute budget exhausted (7 agent-filed disputes across all kinds; \
                       max is 6 per stage).";
        let line = "Dispute budget: 7 of 6 agent-filed disputes used for this stage, 2 of 3 \
                    impact-tests disputes; a filing past either limit parks the stage for an operator.";
        assert_eq!(reason, review);
        assert_eq!(refusal, message);
        assert_eq!(dispute_budget_line(&stage, &impact), line);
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

    #[test]
    fn approval_releases_each_kind_once_and_keeps_the_filed_counts() {
        let mut stage = Stage::default();
        let refusal = DisputeKind::FreezeRefusal { problems: vec![] };
        let kinds = agent_kinds().into_iter().chain([refusal]);
        for kind in kinds.clone() {
            for _ in 0..MAX_DISPUTES_PER_KIND {
                spend(&mut stage, &kind);
            }
        }
        assert_eq!(criterion_exhaustion(&stage), KIND_LIMIT);
        record_approval(&mut stage, 2);
        assert_eq!(stage.tally.approved.amendments, 2);
        assert!(!stage.dispute_budget_exhausted());
        for kind in kinds {
            let mut stage = stage.clone();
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
        assert_eq!(spent_total(&stage), 0);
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
