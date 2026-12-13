//! Contracts `reachable-index-is-checked-against-the-reachable-list` and
//! `failed-reachable-entry-refuses-a-block`: a failing `reachable` entry has a
//! dispute route, filed against the stage's `reachable` list, and an agent's
//! block after such a failure is refused with that route.

use std::fs;

use tempfile::TempDir;

use super::{handle_agent_block_for_session, handle_dispute_criteria, Response};
use crate::fs::stage_store::{load_stage, save_stage};
use crate::handoff::record_attempt_handoff;
use crate::handoff::schema::{
    CompletionAttemptEvidence, CompletionPhase, CriterionResult, VerificationCheckpoint,
    COMPLETION_EVIDENCE_VERSION,
};
use crate::models::dispute::CriterionField;
use crate::models::session::Session;
use crate::models::stage::{AcceptanceCriterion, Stage, StageStatus};
use crate::plan::schema::ReachableCheck;

/// `count` reachable entries.
fn reachable_entries(count: usize) -> Vec<ReachableCheck> {
    (0..count)
        .map(|n| ReachableCheck {
            symbol: format!("unit_{n}"),
            from: "main".into(),
            min_confidence: None,
            description: format!("unit_{n} is reached from main"),
        })
        .collect()
}

/// A stage with one acceptance criterion and three reachable entries whose
/// completion failed.
fn failed_stage() -> TempDir {
    let temp = TempDir::new().unwrap();
    fs::create_dir_all(temp.path().join("stages")).unwrap();
    let stage = Stage {
        id: "s1".into(),
        name: "s1".into(),
        status: StageStatus::CompletedWithFailures,
        session: None,
        acceptance: vec![AcceptanceCriterion::Simple("true".into())],
        reachable: reachable_entries(3),
        ..Stage::default()
    };
    save_stage(&stage, temp.path()).unwrap();
    temp
}

fn file_reachable(temp: &TempDir, index: usize) -> Response {
    handle_dispute_criteria(
        temp.path(),
        "s1",
        CriterionField::Reachable,
        vec![index],
        "the reachable entry names the wrong entry point".into(),
        None,
        None,
    )
    .unwrap()
}

#[test]
fn reachable_index_is_checked_against_the_reachable_list() {
    let temp = failed_stage();
    let filed = file_reachable(&temp, 2);
    assert!(
        matches!(filed, Response::DisputeCreated { .. }),
        "index 2 names the third of three reachable entries: {filed:?}"
    );

    let temp = failed_stage();
    let refused = file_reachable(&temp, 3);
    let Response::Error { message } = refused else {
        panic!("index 3 is past the end of the reachable list: {refused:?}");
    };
    assert!(
        message.contains("out of range for --field reachable"),
        "{message}"
    );
}

const STAGE: &str = "stage-blk";

/// An executing stage with two reachable entries whose session is
/// `session-blk`.
fn executing_stage() -> (TempDir, Session, Stage) {
    let temp = TempDir::new().unwrap();
    fs::create_dir(temp.path().join("handoffs")).unwrap();
    let mut session = Session::new();
    session.id = "session-blk".to_string();
    let mut stage = Stage::new("blk".to_string(), None);
    stage.id = STAGE.to_string();
    stage.status = StageStatus::Executing;
    stage.session = Some(session.id.clone());
    stage.reachable = reachable_entries(2);
    save_stage(&stage, temp.path()).unwrap();
    (temp, session, stage)
}

/// Record a signed `ToolFailed` completion attempt with `results`.
fn record_failed_attempt(temp: &TempDir, session: &Session, stage: &Stage, results: &[&str]) {
    let evidence = CompletionAttemptEvidence {
        version: COMPLETION_EVIDENCE_VERSION,
        stage_id: stage.id.clone(),
        session_id: session.id.clone(),
        commit: "a".repeat(40),
        check_definition_hash: "b".repeat(64),
        exact_command: "loom stage complete stage-blk".to_string(),
        evidence_nonce: "evidence_nonce_000000001".to_string(),
        verification: VerificationCheckpoint {
            criteria: results
                .iter()
                .map(|id| CriterionResult {
                    id: id.to_string(),
                    passed: false,
                    held: false,
                })
                .collect(),
            environment_policy: "stage-host-allowlist-v2".to_string(),
            environment: Vec::new(),
        },
        phase: CompletionPhase::ToolFailed,
        external_failure_code: None,
        diagnostic_first_line: Some("reachable entry 1 failed".to_string()),
        observed_at: "2026-10-20T10:00:00Z".to_string(),
        attestation: None,
    };
    record_attempt_handoff(session, stage, &evidence, temp.path()).unwrap();
}

#[test]
fn failed_reachable_entry_refuses_a_block() {
    let (temp, session, stage) = executing_stage();
    record_failed_attempt(&temp, &session, &stage, &["goal-backward", "reachable-1"]);

    let response =
        handle_agent_block_for_session(temp.path(), STAGE, "the check cannot pass", None).unwrap();

    let Response::Error { message } = response else {
        panic!("expected the block to be refused, got {response:?}");
    };
    assert!(
        message
            .contains("dispute-criteria stage-blk --field reachable --criterion-index 1 --reason"),
        "{message}"
    );
    let after = load_stage(STAGE, temp.path()).unwrap();
    assert_eq!(after.status, StageStatus::Executing);
}
