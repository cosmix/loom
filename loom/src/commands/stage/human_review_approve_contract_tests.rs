//! Contracts `approve-releases-every-dispute-kind` and
//! `approve-releases-the-amendment-cap`: `loom stage human-review --approve`
//! releases every budget that parked the stage, so the next filing of any
//! dispute kind is adjudicated and the next accepted verdict may amend the plan.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::human_review::handle_approve;
use crate::fs::stage_store::{load_stage, save_stage, update_stage};
use crate::models::dispute::{CriterionField, DisputeKind};
use crate::models::stage::dispute_budgets::exhausted;
use crate::models::stage::{AcceptanceCriterion, Stage, StageStatus, StageType};
use crate::plan::amendment::{
    apply_amendment, is_amendment_cap_error, AmendmentField, AmendmentPatch, AmendmentRequest,
};
use crate::stage_service::{handle_dispute_criteria, Response};

/// One value of every dispute kind a stage files.
fn every_dispute_kind() -> Vec<DisputeKind> {
    vec![
        DisputeKind::criterion(CriterionField::Acceptance, vec![0]),
        DisputeKind::Findings {
            finding_ids: vec!["f1".into()],
            evidence: Vec::new(),
        },
        DisputeKind::Contract {
            contract_ids: vec!["c1".into()],
            replacements: Vec::new(),
        },
        DisputeKind::Integrity {
            event_ids: vec!["e1".into()],
            evidence: Vec::new(),
        },
        DisputeKind::ImpactTests {
            test_ids: vec!["t1".into()],
            evidence: Vec::new(),
        },
        DisputeKind::FreezeRefusal {
            problems: vec!["p1".into()],
        },
    ]
}

/// A plan v2 stage parked for review with every dispute budget spent.
fn parked_stage() -> Stage {
    let mut stage = Stage {
        id: "s1".into(),
        name: "s1".into(),
        plan_version: 2,
        stage_type: StageType::Standard,
        status: StageStatus::NeedsHumanReview,
        session: None,
        acceptance: vec![AcceptanceCriterion::Simple("true".into())],
        dispute_count: 3,
        ..Stage::default()
    };
    stage.tally.finding_disputes = 3;
    stage.tally.contract_disputes = 3;
    stage.tally.integrity_disputes = 3;
    stage.tally.impact_disputes = 3;
    stage.tally.freeze_refusal_disputes = 3;
    stage
}

#[test]
fn approve_releases_every_dispute_kind() {
    let temp = TempDir::new().unwrap();
    let work = temp.path();
    fs::create_dir_all(work.join("stages")).unwrap();
    save_stage(&parked_stage(), work).unwrap();

    handle_approve("s1", work).unwrap();

    let stage = load_stage("s1", work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    for kind in every_dispute_kind() {
        assert!(
            !exhausted(&stage, &kind),
            "the {} budget is still exhausted after approve",
            kind.name()
        );
    }
    assert!(!stage.dispute_budget_exhausted());

    update_stage("s1", work, |stage| {
        stage.status = StageStatus::CompletedWithFailures;
        Ok(())
    })
    .unwrap();
    let response = handle_dispute_criteria(
        work,
        "s1",
        CriterionField::Acceptance,
        vec![0],
        "the criterion is wrong".into(),
        None,
        None,
    )
    .unwrap();
    assert!(
        matches!(response, Response::DisputeCreated { .. }),
        "{response:?}"
    );
    let stage = load_stage("s1", work).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
}

/// The `.loom/work` directory and plan of a one-stage plan whose amendment
/// cap is 1, with stage `a` parked for review.
fn capped_plan(temp: &TempDir) -> (std::path::PathBuf, std::path::PathBuf) {
    let work = temp.path().join(".loom/work");
    fs::create_dir_all(work.join("stages")).unwrap();
    let plan = temp.path().join("plan.md");
    fs::write(
        &plan,
        "# Plan\n<!-- loom METADATA -->\n```yaml\nloom:\n  version: 1\n  adjudication:\n    \
         max_amendments_per_stage: 1\n  stages:\n    - id: a\n      name: a\n      \
         working_dir: .\n      acceptance: [one, two]\n```\n<!-- END loom METADATA -->\n",
    )
    .unwrap();
    let stage = Stage {
        id: "a".into(),
        name: "a".into(),
        working_dir: Some(".".into()),
        status: StageStatus::NeedsHumanReview,
        session: None,
        acceptance: vec![
            AcceptanceCriterion::Simple("one".into()),
            AcceptanceCriterion::Simple("two".into()),
        ],
        ..Stage::default()
    };
    save_stage(&stage, &work).unwrap();
    (work, plan)
}

/// Apply verdict `dispute_id`'s replacement of acceptance entry 0 of stage `a`.
fn amend(plan: &Path, work: &Path, dispute_id: &str) -> anyhow::Result<()> {
    let request = AmendmentRequest {
        stage_id: "a".into(),
        field: AmendmentField::Acceptance,
        patch: AmendmentPatch::Replace {
            index: 0,
            value: format!("verdict-{dispute_id}"),
        },
        reason: None,
        dispute_id: Some(dispute_id.into()),
    };
    apply_amendment(plan, work, request).map(|_| ())
}

#[test]
fn approve_releases_the_amendment_cap() {
    if crate::process::sandbox_probe::skip_without_plan_locks("approve_releases_the_amendment_cap")
    {
        return;
    }
    let temp = TempDir::new().unwrap();
    let (work, plan) = capped_plan(&temp);

    amend(&plan, &work, "1").unwrap();
    let capped = amend(&plan, &work, "2").unwrap_err();
    assert!(is_amendment_cap_error(&capped), "{capped:#}");

    handle_approve("a", &work).unwrap();

    amend(&plan, &work, "3").expect("approve releases one more amendment");
    let capped = amend(&plan, &work, "4").unwrap_err();
    assert!(
        is_amendment_cap_error(&capped),
        "approve releases the cap once, then it binds again: {capped:#}"
    );
}
