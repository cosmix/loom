//! `handle_file_dispute` against a real state directory, and the criterion
//! path's `request.md` beside it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::Utc;
use tempfile::TempDir;

use super::*;
use crate::fs::stage_store::save_stage;
use crate::fs::work_dir::WorkDir;
use crate::models::dispute::{CriterionField, FindingSnapshot};
use crate::models::review::Finding;
use crate::models::stage::dispute_budgets::record_approval;
use crate::models::stage::StageStatus;
use crate::plan::schema::AcceptanceCriterion;
use crate::stage_service::{file_freeze_refusal, handle_dispute_criteria, FreezeRefusalFiling};
use crate::verify::contracts::store::{write_freeze, FreezeRecord, FrozenContract};
use crate::verify::contracts::test_support::{red_reports, CONTRACT_ID};
use crate::verify::review::store::{write_round, RecordedFinding, ReviewRound, RECORD_VERSION};

const STAGE: &str = "stage-disp";
const CLAIM: &str = "the parser accepts an empty list";

/// A state directory holding [`STAGE`], executing, built from a plan of
/// `plan_version`, with two acceptance criteria.
fn setup(plan_version: u32) -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let wd = WorkDir::new(tmp.path()).unwrap();
    wd.initialize().unwrap();
    let work_dir = wd.root().to_path_buf();
    let stage = Stage {
        id: STAGE.to_string(),
        name: "Disp".to_string(),
        status: StageStatus::Executing,
        plan_version,
        acceptance: vec![
            AcceptanceCriterion::Simple("echo 0".to_string()),
            AcceptanceCriterion::Simple("echo 1".to_string()),
        ],
        ..Stage::default()
    };
    save_stage(&stage, &work_dir).unwrap();
    (tmp, work_dir)
}

/// Review round 1 of [`STAGE`], raising the one finding `F-1-1`.
fn record_open_finding(work_dir: &Path) {
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: 1,
        agent_id: "reviewer-1".to_string(),
        harvested_at: Utc::now(),
        fingerprint: "sha256:00".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: BTreeMap::new(),
        malformed: None,
        scope: None,
        findings: vec![RecordedFinding {
            id: "F-1-1".to_string(),
            finding: Finding {
                severity: "high".to_string(),
                file: "src/parse.rs".to_string(),
                line: 12,
                claim: CLAIM.to_string(),
                scenario: Some("an empty list".to_string()),
                rule: None,
            },
        }],
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work_dir, STAGE, &round).unwrap();
}

fn findings(evidence: Vec<FindingSnapshot>) -> DisputeKind {
    DisputeKind::Findings {
        finding_ids: vec!["F-1-1".to_string()],
        evidence,
    }
}

fn file(work_dir: &Path, kind: DisputeKind) -> Response {
    handle_file_dispute(work_dir, STAGE, kind, "wrong".to_string(), None).unwrap()
}

fn request_path(work_dir: &Path, id: u32) -> PathBuf {
    work_dir.join(format!("disputes/{STAGE}/{id}/request.md"))
}

/// The frontmatter of dispute `id`'s `request.md`.
fn frontmatter(work_dir: &Path, id: u32) -> serde_json::Value {
    let content = std::fs::read_to_string(request_path(work_dir, id)).unwrap();
    crate::yaml::from_str(content.split("---").nth(1).unwrap()).unwrap()
}

fn created(response: Response) -> u32 {
    match response {
        Response::DisputeCreated { id } => id,
        other => panic!("expected a filed dispute, got {other:?}"),
    }
}

fn refusal(response: Response) -> String {
    match response {
        Response::Error { message } => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn finding_dispute_records_kind_and_evidence() {
    let (_tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);

    let id = created(file(&work_dir, findings(Vec::new())));

    let yaml = frontmatter(&work_dir, id);
    assert_eq!(yaml["kind"], serde_json::Value::from("findings"));
    assert_eq!(yaml["finding_ids"][0], serde_json::Value::from("F-1-1"));
    assert_eq!(yaml["evidence"][0]["id"], serde_json::Value::from("F-1-1"));
    assert_eq!(yaml["evidence"][0]["round"], serde_json::Value::from(1));
    assert_eq!(
        yaml["evidence"][0]["finding"]["claim"],
        serde_json::Value::from(CLAIM)
    );
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    assert_eq!((stage.tally.finding_disputes, stage.dispute_count), (1, 0));
}

#[test]
fn finding_dispute_budget_escalates_to_human_review() {
    let (_tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);
    for expected in 1..=MAX_DISPUTES_PER_KIND {
        assert_eq!(created(file(&work_dir, findings(Vec::new()))), expected);
    }

    let worker_dir = work_dir.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(file(&worker_dir, findings(Vec::new())));
    });
    let message = refusal(
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("budget refusal deadlocked on the stage lock"),
    );

    assert!(message.contains("Dispute budget exhausted"), "{message}");
    assert!(!request_path(&work_dir, MAX_DISPUTES_PER_KIND + 1).exists());
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.tally.finding_disputes, MAX_DISPUTES_PER_KIND);
    let review_reason = stage.review_reason.unwrap_or_default();
    assert!(
        review_reason.contains("findings disputes filed"),
        "{review_reason}"
    );
}

/// Approval moves the baseline, so a kind whose budget was spent files again
/// while its filed counter keeps growing.
#[test]
fn an_approved_findings_budget_files_again() {
    let (_tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);
    update_stage(STAGE, &work_dir, |stage| {
        stage.tally.finding_disputes = MAX_DISPUTES_PER_KIND;
        record_approval(stage, 0);
        Ok(())
    })
    .unwrap();

    created(file(&work_dir, findings(Vec::new())));

    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.tally.finding_disputes, MAX_DISPUTES_PER_KIND + 1);
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
}

#[test]
fn an_approved_contract_budget_files_again() {
    let (_tmp, work_dir) = setup(2);
    let contract = freeze_contract(&work_dir);
    update_stage(STAGE, &work_dir, |stage| {
        stage.tally.contract_disputes = MAX_DISPUTES_PER_KIND;
        record_approval(stage, 0);
        Ok(())
    })
    .unwrap();

    created(file(&work_dir, contract));

    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.tally.contract_disputes, MAX_DISPUTES_PER_KIND + 1);
}

#[test]
fn criterion_dispute_behaviour_is_unchanged() {
    let (_tmp, work_dir) = setup(1);

    let response = handle_dispute_criteria(
        &work_dir,
        STAGE,
        CriterionField::Acceptance,
        vec![1],
        "criterion 1 is unrunnable".to_string(),
        Some("abc1234".to_string()),
        Some("exit 127".to_string()),
    )
    .unwrap();
    let id = created(response);

    let yaml = frontmatter(&work_dir, id);
    let mut keys: Vec<&str> = yaml
        .as_object()
        .unwrap()
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    let expected = [
        "created_at",
        "criterion_indices",
        "evidence_commit",
        "failure_output",
        "field",
        "fix_attempts_at_dispute",
        "id",
        "kind",
        "reason",
        "stage_id",
    ];
    assert_eq!(keys, expected);
    assert_eq!(yaml["kind"], serde_json::Value::from("criterion"));
    assert_eq!(yaml["criterion_indices"], serde_json::json!([1]));
    let content = std::fs::read_to_string(request_path(&work_dir, id)).unwrap();
    assert!(content.ends_with(&format!("# Dispute request {id} for stage {STAGE}\n")));
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    assert_eq!((stage.dispute_count, stage.tally.evidence_rounds), (1, 0));
    assert_eq!(
        stage.review_reason.as_deref(),
        Some("criterion 1 is unrunnable")
    );
}

#[test]
fn the_daemon_records_its_own_evidence_not_the_callers() {
    let (_tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);
    let open = open_findings(&work_dir, STAGE).unwrap();
    let mut forged = select_findings(&open, &["F-1-1".to_string()]).unwrap();
    forged[0].finding.claim = "a finding nobody raised".to_string();

    let id = created(file(&work_dir, findings(forged)));

    let yaml = frontmatter(&work_dir, id);
    assert_eq!(
        yaml["evidence"][0]["finding"]["claim"],
        serde_json::Value::from(CLAIM)
    );
}

#[test]
fn an_id_that_does_not_exist_is_refused_before_anything_is_written() {
    let (_tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);
    let unknown = DisputeKind::Findings {
        finding_ids: vec!["F-9-9".to_string()],
        evidence: Vec::new(),
    };
    let contract = DisputeKind::Contract {
        contract_ids: vec![CONTRACT_ID.to_string()],
        replacements: Vec::new(),
    };

    let not_open = refusal(file(&work_dir, unknown));
    let not_frozen = refusal(file(&work_dir, contract));

    assert!(
        not_open.contains("names no open review finding"),
        "{not_open}"
    );
    assert!(not_frozen.contains("are not frozen"), "{not_frozen}");
    assert!(!request_path(&work_dir, 1).exists());
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
}

/// Freeze [`STAGE`]'s contract [`CONTRACT_ID`], holding no file, give the
/// stage the contract and its worktree, and return a dispute of the contract.
fn freeze_contract(work_dir: &Path) -> DisputeKind {
    let repo_root = work_dir.parent().unwrap().parent().unwrap();
    std::fs::create_dir_all(repo_root.join(".worktrees").join(STAGE)).unwrap();
    crate::fs::stage_store::update_stage(STAGE, work_dir, |stage| {
        stage.contracts = vec![crate::verify::contracts::test_support::contract()];
        Ok(())
    })
    .unwrap();
    let record = FreezeRecord {
        version: crate::verify::contracts::store::FREEZE_RECORD_VERSION,
        stage_id: STAGE.to_string(),
        session_id: "session-contract".to_string(),
        frozen_at: Utc::now(),
        base: "main".to_string(),
        files: Vec::new(),
        contracts: red_reports().iter().map(FrozenContract::from).collect(),
    };
    write_freeze(work_dir, &record, &[]).unwrap();
    DisputeKind::Contract {
        contract_ids: vec![CONTRACT_ID.to_string()],
        replacements: Vec::new(),
    }
}

#[test]
fn a_frozen_contract_can_be_disputed() {
    let (_tmp, work_dir) = setup(2);
    let contract = freeze_contract(&work_dir);

    let id = created(file(&work_dir, contract));

    assert_eq!(
        frontmatter(&work_dir, id)["contract_ids"][0],
        serde_json::Value::from(CONTRACT_ID)
    );
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.tally.contract_disputes, 1);
}

/// The status summary numbers the dispute under adjudication by every kind
/// the stage filed. A plan v2 stage never spends the criterion-only
/// `dispute_count`, so a summary that read it showed "dispute 0" on every
/// cycle.
#[test]
fn the_status_summary_numbers_each_dispute_cycle_across_kinds() {
    let (tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);
    let contract = freeze_contract(&work_dir);
    let summary_count = || {
        let data =
            crate::status::data::collect_status_data(&WorkDir::new(tmp.path()).unwrap()).unwrap();
        let summary = data.stages.into_iter().find(|s| s.id == STAGE).unwrap();
        (summary.status, summary.dispute_count)
    };
    let adjudicating = StageStatus::NeedsAdjudication;

    created(file(&work_dir, findings(Vec::new())));
    assert_eq!(summary_count(), (adjudicating.clone(), 1));
    for (expected, kind) in [(2, contract), (3, findings(Vec::new()))] {
        // The verdict requeues the stage; its next session disputes again.
        update_stage(STAGE, &work_dir, |s| {
            s.try_transition(StageStatus::Queued)?;
            s.try_transition(StageStatus::Executing)
        })
        .unwrap();
        created(file(&work_dir, kind));
        assert_eq!(summary_count(), (adjudicating.clone(), expected));
    }
    assert_eq!(load_stage(STAGE, &work_dir).unwrap().dispute_count, 0);
}

#[test]
fn a_plan_version_1_stage_disputes_only_its_criteria() {
    let (_tmp, work_dir) = setup(1);
    record_open_finding(&work_dir);

    let message = refusal(file(&work_dir, findings(Vec::new())));

    assert!(message.contains("not a plan version 2 stage"), "{message}");
    assert!(!request_path(&work_dir, 1).exists());
    assert_eq!(
        load_stage(STAGE, &work_dir).unwrap().tally.finding_disputes,
        0
    );
}

/// The socket's handler, which the operator reaches with its token and an
/// empty session id, refuses a freeze refusal on a stage that would take one.
#[test]
fn the_socket_handler_refuses_a_freeze_refusal() {
    use super::freeze_refusal_tests::{contract_phase, freeze_refusal, request_path};
    let (_tmp, work_dir) = contract_phase(crate::models::session::SessionType::Contract);
    let stage_id = super::freeze_refusal_tests::FREEZE_STAGE;

    let response = crate::stage_service::handle_file_dispute(
        &work_dir,
        stage_id,
        freeze_refusal(),
        "r".into(),
        None,
    )
    .unwrap();

    let crate::stage_service::Response::Error { message } = response else {
        panic!("expected a refusal, got {response:?}");
    };
    assert!(message.contains("filed by loom only"), "{message}");
    assert!(!request_path(&work_dir, 1).exists());
}

#[test]
fn a_refused_file_dispute_writes_no_request() {
    let (_tmp, work_dir) = setup(2);
    record_open_finding(&work_dir);
    update_stage(STAGE, &work_dir, |stage| {
        stage.status = StageStatus::Completed;
        Ok(())
    })
    .unwrap();

    let message = refusal(file(&work_dir, findings(Vec::new())));

    assert!(message.contains("cannot dispute stage"), "{message}");
    assert!(!request_path(&work_dir, 1).exists());
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.tally.finding_disputes, 0);
}

/// The review reason the stage-wide cap records.
const STAGE_CAP_REASON: &str =
    "Dispute budget exhausted (6 of 6 agent-filed disputes across all kinds); \
     decide with loom stage human-review stage-disp (approve releases every dispute budget)";

const STAGE_CAP_REFUSAL: &str =
    "Dispute budget exhausted (6 agent-filed disputes across all kinds; max is 6 per stage).";

fn file_criterion(work_dir: &Path) -> Response {
    handle_dispute_criteria(
        work_dir,
        STAGE,
        CriterionField::Acceptance,
        vec![0],
        "the criterion is wrong".to_string(),
        None,
        None,
    )
    .unwrap()
}

/// The verdict requeues the stage and its next session runs it.
fn run_again(work_dir: &Path) {
    update_stage(STAGE, work_dir, |stage| {
        stage.try_transition(StageStatus::Queued)?;
        stage.try_transition(StageStatus::Executing)
    })
    .unwrap();
}

/// Six filings across the findings, contract and criterion kinds, leaving
/// [`STAGE`] executing.
fn file_six_mixed(work_dir: &Path) {
    record_open_finding(work_dir);
    let contract = freeze_contract(work_dir);
    for _ in 0..2 {
        for kind in [findings(Vec::new()), contract.clone()] {
            created(file(work_dir, kind));
            run_again(work_dir);
        }
        created(file_criterion(work_dir));
        run_again(work_dir);
    }
}

fn assert_parked_on_the_stage_cap(work_dir: &Path, response: Response) {
    assert_eq!(refusal(response), STAGE_CAP_REFUSAL);
    assert!(!request_path(work_dir, 7).exists());
    let stage = load_stage(STAGE, work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.review_reason.as_deref(), Some(STAGE_CAP_REASON));
}

#[test]
fn a_seventh_agent_filing_of_an_unused_kind_parks_the_stage() {
    use crate::models::impact::{FailureKind, ImpactFailure};
    use crate::verify::impact_tests::{record_observed, ObservedImpact};

    let (_tmp, work_dir) = setup(2);
    file_six_mixed(&work_dir);
    let failure = ImpactFailure {
        failed_tests: Vec::new(),
        id: "IT-pytest:.".to_string(),
        command: "pytest tests/test_parse.py".to_string(),
        tests: vec!["tests/test_parse.py::test_empty".to_string()],
        selection_digest: "digest".to_string(),
        kind: FailureKind::Fails { failed: Some(1) },
        base: "it passes at the stage's base".to_string(),
        accepted: None,
        output: "1 failed".to_string(),
    };
    record_observed(&work_dir, STAGE, &ObservedImpact::of(&[failure])).unwrap();
    let impact = DisputeKind::ImpactTests {
        test_ids: vec!["IT-pytest:.".to_string()],
        evidence: Vec::new(),
    };

    assert_parked_on_the_stage_cap(&work_dir, file(&work_dir, impact));
    let stage = load_stage(STAGE, &work_dir).unwrap();
    assert_eq!(stage.tally.impact_disputes, 0);
}

#[test]
fn the_criterion_path_refuses_a_seventh_agent_filing() {
    let (_tmp, work_dir) = setup(2);
    update_stage(STAGE, &work_dir, |stage| {
        stage.tally.finding_disputes = 3;
        stage.tally.contract_disputes = 3;
        Ok(())
    })
    .unwrap();

    assert_parked_on_the_stage_cap(&work_dir, file_criterion(&work_dir));
    assert_eq!(load_stage(STAGE, &work_dir).unwrap().dispute_count, 0);
}

/// The daemon's freeze refusals are not agent filings: six of those leave the
/// freeze-refusal budget whole, and it ends at its own third.
#[test]
fn a_freeze_refusal_is_filed_after_six_agent_disputes() {
    use super::freeze_refusal_tests::{contract_phase, FREEZE_STAGE};

    let (_tmp, work_dir) = contract_phase(crate::models::session::SessionType::Contract);
    update_stage(FREEZE_STAGE, &work_dir, |stage| {
        stage.dispute_count = 2;
        stage.tally.finding_disputes = 2;
        stage.tally.contract_disputes = 2;
        Ok(())
    })
    .unwrap();
    let refuse = |key: &str| {
        let problems = vec!["freeze failed".to_string()];
        file_freeze_refusal(&work_dir, FREEZE_STAGE, problems, key).unwrap()
    };

    for key in ["first", "second", "third"] {
        let filed = refuse(key);
        assert!(matches!(filed, FreezeRefusalFiling::Filed(_)), "{filed:?}");
        update_stage(FREEZE_STAGE, &work_dir, |stage| {
            stage.status = StageStatus::Executing;
            Ok(())
        })
        .unwrap();
    }
    let fourth = refuse("fourth");

    assert!(
        matches!(fourth, FreezeRefusalFiling::Declined(_)),
        "{fourth:?}"
    );
    let stage = load_stage(FREEZE_STAGE, &work_dir).unwrap();
    assert_eq!(stage.tally.freeze_refusal_disputes, 3);
}
