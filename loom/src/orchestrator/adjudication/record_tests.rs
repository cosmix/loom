use super::*;
use crate::fs::safe_read::OverLimit;
use crate::models::dispute::{request_file, CriterionField, DisputeRequest, DisputeVerdictRecord};
use crate::models::stage::Stage;
use crate::plan::schema::AcceptanceCriterion;
use chrono::Utc;
use std::path::PathBuf;

fn setup(status: StageStatus) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().to_path_buf();
    std::fs::create_dir_all(work.join("stages")).unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        name: "s1".to_string(),
        status,
        acceptance: vec![AcceptanceCriterion::Simple("cargo test".to_string())],
        ..Stage::default()
    };
    crate::fs::stage_store::save_stage(&stage, &work).unwrap();
    (tmp, work)
}

fn write_request(work: &Path, dispute_id: u32) {
    write_request_kind(
        work,
        dispute_id,
        DisputeKind::criterion(CriterionField::Acceptance, vec![0]),
    );
}

fn write_request_kind(work: &Path, dispute_id: u32, kind: DisputeKind) {
    let disputes_root = work.join("disputes");
    std::fs::create_dir_all(disputes_root.join("s1").join(dispute_id.to_string())).unwrap();
    let req = DisputeRequest {
        id: dispute_id,
        stage_id: "s1".to_string(),
        kind,
        reason: "impossible".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: Utc::now(),
    };
    let yaml = crate::yaml::to_string(&req).unwrap();
    std::fs::write(
        request_file(&disputes_root, "s1", dispute_id),
        format!("---\n{yaml}---\n\n# Dispute\n"),
    )
    .unwrap();
}

fn write_json(work: &Path, body: &serde_json::Value) -> PathBuf {
    let path = work.join("draft.json");
    std::fs::write(&path, body.to_string()).unwrap();
    path
}

fn reject_json() -> serde_json::Value {
    serde_json::json!({
        "verdict": "reject",
        "reasoning": "the criterion is correct",
        "citations": [{"file": "src/a.rs", "excerpt": "fn a", "claim": "exists"}]
    })
}

fn edit_dispute(work: &Path) {
    use crate::models::integrity::{EventKind, IntegrityEvent};
    let event = IntegrityEvent {
        id: "TI-edit-test.rs".into(),
        kind: EventKind::AssertionEdit,
        language: None,
        path: Some("test.rs".into()),
        base: None,
        current: None,
        current_sha256: Some("abc".into()),
        detail: Vec::new(),
    };
    write_request_kind(
        work,
        1,
        DisputeKind::Integrity {
            event_ids: vec![event.id.clone()],
            evidence: vec![event],
        },
    );
}

fn recorded_model(work: &Path, session: Option<String>) -> String {
    record_verdict_text(work, "s1", 1, &reject_json().to_string(), session).unwrap();
    let content = std::fs::read_to_string(verdict_file(&work.join("disputes"), "s1", 1)).unwrap();
    crate::yaml::from_str::<DisputeVerdictRecord>(content.split("---").nth(1).unwrap())
        .unwrap()
        .model
}

#[test]
fn verdict_keeps_launch_model_after_config_changes() {
    use crate::models::{dispute::AdjudicationSlot, session::Session};
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    edit_dispute(&work);
    let mut judge =
        Session::new_adjudication("s1").with_adjudication_slot(AdjudicationSlot::AssertionEdit);
    judge.launch_model = Some("sonnet".into());
    crate::fs::session_files::save_session(&judge, &work).unwrap();
    std::fs::write(
        work.join("config.toml"),
        "[models]\nadjudication_edit_model = 'haiku'",
    )
    .unwrap();
    assert_eq!(recorded_model(&work, Some(judge.id)), "sonnet");
}

#[test]
fn manual_verdict_uses_the_dispute_slot() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    edit_dispute(&work);
    std::fs::write(
        work.join("config.toml"),
        "[models]\nadjudication_edit_model = 'haiku'",
    )
    .unwrap();
    assert_eq!(recorded_model(&work, None), "haiku");
}

#[test]
fn records_a_valid_verdict() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let _user = crate::user_config::redirect_user_config(work.join("user.toml"));
    std::fs::write(work.join("config.toml"), "[adjudication]\nmodel = 'haiku'").unwrap();
    let json = write_json(&work, &reject_json());

    assert_eq!(
        record_verdict(&work, "s1", 1, &json, Some("session-test".to_string())).unwrap(),
        AdjudicateOutcome::Recorded
    );

    let path = verdict_file(&work.join("disputes"), "s1", 1);
    let content = std::fs::read_to_string(&path).unwrap();
    assert!(content.contains("reject"));
    // The record must parse back as the daemon reads it.
    let record: DisputeVerdictRecord =
        crate::yaml::from_str(content.split("---").nth(1).unwrap()).unwrap();
    assert_eq!(record.stage_id, "s1");
    assert_eq!(record.model, "opus");
    assert_eq!(record.adjudicator_attempt_count, 1);
    assert_eq!(record.session_id.as_deref(), Some("session-test"));
}

#[test]
fn refuses_a_symlinked_verdict_file_without_recording_it() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let target = write_json(&work, &reject_json());
    let draft = work.join("link.json");
    std::os::unix::fs::symlink(&target, &draft).unwrap();

    let error = record_verdict(&work, "s1", 1, &draft, None).unwrap_err();
    assert!(error.to_string().contains("Failed to read verdict file"));
    assert!(!verdict_file(&work.join("disputes"), "s1", 1).exists());
}

#[test]
fn refuses_an_oversized_verdict_file_without_recording_it() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let mut body = reject_json().to_string().into_bytes();
    body.resize(MAX_LOG_BYTES + 1, b' ');
    let draft = work.join("draft.json");
    std::fs::write(&draft, body).unwrap();

    let error = record_verdict(&work, "s1", 1, &draft, None).unwrap_err();
    assert!(error.downcast_ref::<OverLimit>().is_some(), "{error:#}");
    assert!(!verdict_file(&work.join("disputes"), "s1", 1).exists());
}

#[test]
fn records_a_relayed_verdict_text_under_the_same_guards() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let raw = reject_json().to_string();

    assert_eq!(
        record_verdict_text(&work, "s1", 1, &raw, Some("session-judge".to_string())).unwrap(),
        AdjudicateOutcome::Recorded
    );
    let err = record_verdict_text(&work, "s1", 1, &raw, None).unwrap_err();
    assert!(format!("{err:#}").contains("already been recorded"));
}

#[test]
fn an_accept_patching_an_unfiled_index_is_refused_and_nothing_is_written() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let raw = serde_json::json!({
        "verdict": "accept",
        "reasoning": "the criterion is wrong",
        "citations": [{"file": "src/a.rs", "line": 1, "excerpt": "fn a", "claim": "missing"}],
        "plan_patch": {
            "field": "acceptance",
            "patches": [{"op": "delete", "index": 1}],
            "reason": "wrong entry"
        }
    })
    .to_string();

    let err = record_verdict_text(&work, "s1", 1, &raw, None).unwrap_err();
    let text = format!("{err:#}");
    assert!(text.contains("was not recorded"), "{text}");
    assert!(text.contains("did not file"), "{text}");
    assert!(text.contains("filed indices 0"), "{text}");
    assert!(!verdict_file(&work.join("disputes"), "s1", 1).exists());
}

#[test]
fn refuses_when_the_stage_is_not_under_adjudication() {
    let (_tmp, work) = setup(StageStatus::Executing);
    write_request(&work, 1);
    let json = write_json(&work, &reject_json());
    let err = record_verdict(&work, "s1", 1, &json, None).unwrap_err();
    assert!(format!("{err:#}").contains("not NeedsAdjudication"));
    assert!(!verdict_file(&work.join("disputes"), "s1", 1).exists());
}

#[test]
fn refuses_a_verdict_for_a_dispute_that_was_never_filed() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    let json = write_json(&work, &reject_json());
    let err = record_verdict(&work, "s1", 7, &json, None).unwrap_err();
    assert!(format!("{err:#}").contains("No readable dispute 7"));
}

#[test]
fn refuses_to_replace_a_recorded_verdict() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let json = write_json(&work, &reject_json());
    record_verdict(&work, "s1", 1, &json, None).unwrap();

    let err = record_verdict(&work, "s1", 1, &json, None).unwrap_err();
    assert!(format!("{err:#}").contains("already been recorded"));
}

#[test]
fn concurrent_recorders_publish_one_complete_verdict() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let workers: Vec<_> = ["first", "second"]
        .into_iter()
        .map(|id| {
            let work = work.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut verdict = reject_json();
                verdict["reasoning"] = id.into();
                barrier.wait();
                (
                    id,
                    record_verdict_text(&work, "s1", 1, &verdict.to_string(), Some(id.into())),
                )
            })
        })
        .collect();
    let results: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    let winners: Vec<_> = results
        .iter()
        .filter(|(_, result)| result.is_ok())
        .collect();
    assert_eq!(winners.len(), 1);
    let error = results
        .iter()
        .find_map(|(_, result)| result.as_ref().err())
        .unwrap();
    assert!(format!("{error:#}").contains("already been recorded"));
    let path = verdict_file(&work.join("disputes"), "s1", 1);
    let record = super::super::scan::read_verdict_record(&path).unwrap();
    assert_eq!(record.session_id.as_deref(), Some(winners[0].0));
}

#[test]
fn degenerate_verdict_escalates_instead_of_recording() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    // needs-more-evidence with no questions is the one shape that would
    // loop forever if recorded.
    let json = write_json(
        &work,
        &serde_json::json!({"verdict": "needs-more-evidence", "questions": []}),
    );

    match record_verdict(&work, "s1", 1, &json, None).unwrap() {
        AdjudicateOutcome::Escalated(reason) => assert!(!reason.is_empty()),
        other => panic!("expected escalation, got {other:?}"),
    }
    assert!(!verdict_file(&work.join("disputes"), "s1", 1).exists());
    let after = crate::fs::stage_store::load_stage("s1", &work).unwrap();
    assert_eq!(after.status, StageStatus::NeedsHumanReview);
    // Left open, the unanswered dispute would be judged again after approval.
    assert!(is_closed(&dispute_dir(&work.join("disputes"), "s1", 1)));
}

#[test]
fn unparseable_output_is_recorded_as_needs_more_evidence() {
    let (_tmp, work) = setup(StageStatus::NeedsAdjudication);
    write_request(&work, 1);
    let path = work.join("draft.json");
    std::fs::write(&path, "I could not decide.").unwrap();

    assert_eq!(
        record_verdict(&work, "s1", 1, &path, None).unwrap(),
        AdjudicateOutcome::Recorded
    );
    let content = std::fs::read_to_string(verdict_file(&work.join("disputes"), "s1", 1)).unwrap();
    assert!(content.contains("needs-more-evidence"));
}

#[test]
fn a_stage_worktree_session_may_not_record_a_verdict() {
    assert!(refuse_worktree_session(None).is_ok());
    assert!(refuse_worktree_session(Some("  ")).is_ok());
    let err = refuse_worktree_session(Some("/repo/.worktrees/s1")).unwrap_err();
    assert!(format!("{err:#}").contains("may not judge its own disputed criterion"));
}
