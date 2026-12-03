//! Contracts for which verdicts hold a stage for the daemon's completion run
//! (`NeedsAdjudication`, no session) and which still re-queue it, each driven
//! through `AdjudicatorRegistry::apply_verdict` from the files the daemon reads.

use serde_json::json;
use std::path::Path;
use tempfile::TempDir;

use super::contract_verdict_fixtures::{contract_kind, frozen_contract_fixture, rulings_verdict};
use super::tests::{make_stage, write_request, write_stage, write_verdict};
use super::{is_held_for_completion, AdjudicatorRegistry};
use crate::fs::stage_store::load_stage;
use crate::models::dispute::{
    Citation, ContractRulingKind, DisputeKind, DisputeVerdict, FileReplacement, FindingRuling,
    FindingSnapshot, PlanPatch,
};
use crate::models::integrity::{EventKind, IntegrityEvent};
use crate::models::review::RulingKind;
use crate::models::stage::StageStatus;
use crate::utils::sha256_hex;
use crate::verify::contracts::test_support::{CONTRACT_CONTENT, CONTRACT_FILE, CONTRACT_ID};

fn work_dir() -> TempDir {
    let tmp = TempDir::new().unwrap();
    std::fs::create_dir_all(tmp.path().join("stages")).unwrap();
    tmp
}

fn apply(work: &Path, stage_id: &str) {
    AdjudicatorRegistry::new()
        .apply_verdict(work, stage_id, 1)
        .unwrap();
}

fn citations() -> Vec<Citation> {
    vec![Citation {
        file: "src/a.rs".to_string(),
        line: Some(4),
        excerpt: "let x = y;".to_string(),
        claim: "the disputed change is sound".to_string(),
    }]
}

fn accept_without_patch() -> DisputeVerdict {
    DisputeVerdict::Accept {
        plan_patch: PlanPatch { inner: json!({}) },
        citations: citations(),
        reasoning: "the disputed change is sound".to_string(),
    }
}

#[test]
fn accepted_integrity_verdict_holds_the_stage() {
    let tmp = work_dir();
    let work = tmp.path();
    write_stage(work, &make_stage("s1"));
    let event = IntegrityEvent {
        id: "TI-assert-rust".to_string(),
        kind: EventKind::AssertTotal,
        language: Some("rust".to_string()),
        path: None,
        base: Some(120),
        current: Some(118),
        current_sha256: None,
        detail: Vec::new(),
    };
    let kind = DisputeKind::Integrity {
        event_ids: vec![event.id.clone()],
        evidence: vec![event],
    };
    write_request(work, "s1", 1, kind);
    write_verdict(work, "s1", 1, accept_without_patch(), 1);

    apply(work, "s1");

    let stage = load_stage("s1", work).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    assert_eq!(stage.session, None);
    assert!(work.join("disputes/s1/1/applied.marker").exists());
    assert!(is_held_for_completion(work, &stage));
}

fn ruling(finding: &str, ruling: RulingKind) -> FindingRuling {
    FindingRuling {
        finding: finding.to_string(),
        ruling,
        target_stage: None,
        reasoning: "judged on the cited lines".to_string(),
        citations: citations(),
    }
}

#[test]
fn findings_verdict_upholding_one_finding_requeues() {
    let tmp = work_dir();
    let work = tmp.path();
    write_stage(work, &make_stage("s1"));
    let kind = DisputeKind::Findings {
        finding_ids: vec!["F-1-1".to_string(), "F-1-2".to_string()],
        evidence: Vec::<FindingSnapshot>::new(),
    };
    write_request(work, "s1", 1, kind);
    let rulings = vec![
        ruling("F-1-1", RulingKind::Dismiss),
        ruling("F-1-2", RulingKind::Uphold),
    ];
    write_verdict(work, "s1", 1, DisputeVerdict::Rulings { rulings }, 1);

    apply(work, "s1");

    let stage = load_stage("s1", work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(!is_held_for_completion(work, &stage));
}

#[test]
fn accepted_contract_verdict_requeues() {
    let (_tmp, work, worktree) = frozen_contract_fixture();
    let edited = "#[test]\nfn rejects_x() { assert!(reject(\"x\")); }\n";
    let replacement = FileReplacement {
        file: CONTRACT_FILE.to_string(),
        content: edited.to_string(),
        base_sha256: Some(sha256_hex(CONTRACT_CONTENT)),
    };
    write_request(
        &work,
        "s1",
        1,
        contract_kind(&[CONTRACT_ID], vec![replacement]),
    );
    let accept = rulings_verdict(&[(CONTRACT_ID, ContractRulingKind::Accept)], json!({}));
    write_verdict(&work, "s1", 1, accept, 1);

    apply(&work, "s1");

    let written = std::fs::read(worktree.join(CONTRACT_FILE)).unwrap();
    assert_eq!(written, edited.as_bytes());
    let stage = load_stage("s1", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(!is_held_for_completion(&work, &stage));
}
