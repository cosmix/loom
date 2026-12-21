//! Contracts for a verdict that holds the stage for the daemon's completion:
//! the session that waited for it stays alive and named, and a failed held
//! completion hands the stage back to that same session instead of queuing
//! a fresh one.

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::governor_tests::assign_stage_session;
use super::tests::{executing_stage, handoff_work_dir, orchestrator_for, recorded_session};
use super::*;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::fs::verdict_wait_lease::VerdictWaitLease;
use crate::models::dispute::{
    request_file, verdict_file, Citation, DisputeKind, DisputeRequest, DisputeVerdict,
    DisputeVerdictRecord, PlanPatch,
};
use crate::models::integrity::{EventKind, IntegrityEvent};
use crate::models::session::Session;
use crate::orchestrator::adjudication::{feedback, hand_back_held_stage, AdjudicatorRegistry};
use crate::orchestrator::terminal::launch::{session_scratch_dir, write_test_pid_identity};
use crate::test_stand_in::{orphan, require_orphan_signals, Orphan};

/// `test-stage` under adjudication, not yet naming a session.
fn adjudicating_stage(work: &Path) {
    executing_stage(work);
    update_stage("test-stage", work, |stage| {
        stage.try_request_adjudication(None)
    })
    .unwrap();
}

/// `adjudicating_stage` naming a recorded session that is a live stand-in process and
/// an orchestrator tracking it.
fn disputing_stage(work: &Path, root: &Path) -> (Session, Orphan, Orchestrator) {
    adjudicating_stage(work);
    let session = recorded_session(work);
    assign_stage_session(work, &session.id);
    let stand_in = orphan();
    write_test_pid_identity(work, &session, stand_in.pid()).unwrap();
    assert!(crate::process::is_process_alive(stand_in.pid()));
    let mut orchestrator = orchestrator_for(work, root);
    orchestrator
        .active_sessions
        .insert("test-stage".to_string(), session.clone());
    (session, stand_in, orchestrator)
}

/// The verdict-wait lease of `session`, held until the value drops; its
/// scratch directory is created 0700 as the launch creates it.
fn take_lease(work: &Path, session: &Session) -> VerdictWaitLease {
    let dir: PathBuf = session_scratch_dir(work, &session.id).unwrap();
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)
        .unwrap();
    VerdictWaitLease::acquire(&dir, "test-stage", &session.id).unwrap()
}

/// Dispute 1 of `test-stage`: an integrity dispute with an accepted verdict,
/// the verdict that holds the stage for the daemon's own completion run.
fn write_accepted_integrity_dispute(work: &Path) {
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
    let disputes_root = work.join("disputes");
    std::fs::create_dir_all(disputes_root.join("test-stage").join("1")).unwrap();
    let request = DisputeRequest {
        id: 1,
        stage_id: "test-stage".to_string(),
        kind,
        reason: "criterion impossible".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: chrono::Utc::now(),
    };
    let yaml = crate::yaml::to_string(&request).unwrap();
    std::fs::write(
        request_file(&disputes_root, "test-stage", 1),
        format!("---\n{yaml}---\n\n# Dispute test-stage/1\n"),
    )
    .unwrap();
    write_accept_verdict(&disputes_root);
}

fn write_accept_verdict(disputes_root: &Path) {
    let record = DisputeVerdictRecord {
        id: 1,
        stage_id: "test-stage".to_string(),
        verdict: DisputeVerdict::Accept {
            plan_patch: PlanPatch { inner: json!({}) },
            citations: vec![Citation {
                file: "src/a.rs".to_string(),
                line: Some(4),
                excerpt: "let x = y;".to_string(),
                claim: "the disputed change is sound".to_string(),
            }],
            reasoning: "the disputed change is sound".to_string(),
        },
        adjudicator_attempt_count: 1,
        created_at: chrono::Utc::now(),
        model: "test".to_string(),
        session_id: None,
    };
    let yaml = crate::yaml::to_string(&record).unwrap();
    std::fs::write(
        verdict_file(disputes_root, "test-stage", 1),
        format!("---\n{yaml}---\n\n# Verdict test-stage/1\n"),
    )
    .unwrap();
}

#[test]
fn held_verdict_keeps_the_waiting_session() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let (session, stand_in, mut orchestrator) = disputing_stage(&work, temp.path());
    write_accepted_integrity_dispute(&work);
    let lease = take_lease(&work, &session);

    orchestrator.apply_pending_verdicts().unwrap();

    assert!(
        work.join("disputes/test-stage/1/applied.marker").exists(),
        "the accepted verdict must be applied"
    );
    assert!(
        crate::process::is_process_alive(stand_in.pid()),
        "the session waiting on its verdict must not be retired by the hold"
    );
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.session.as_deref(), Some(session.id.as_str()));
    assert!(
        matches!(
            stage.status,
            StageStatus::NeedsAdjudication | StageStatus::Executing
        ),
        "the stage must hold or resume, not be queued: {}",
        stage.status
    );
    drop(lease);
}

#[test]
fn failed_held_completion_resumes_the_waiting_session() {
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    adjudicating_stage(&work);
    assign_stage_session(&work, "session-waiting");
    write_accepted_integrity_dispute(&work);
    AdjudicatorRegistry::new()
        .apply_verdict(&work, "test-stage", 1)
        .unwrap();
    assert!(work.join("disputes/test-stage/1/applied.marker").exists());
    let held = load_stage("test-stage", &work).unwrap();
    assert_eq!(held.status, StageStatus::NeedsAdjudication);
    assert!(!held.held);

    let handed = hand_back_held_stage(&work, "test-stage", &["criterion 1 failed".to_string()]);

    assert!(handed.unwrap(), "the held stage must be handed back");
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some("session-waiting"));
    let content = feedback::read_feedback(&work, "test-stage")
        .unwrap()
        .unwrap_or_default();
    assert!(content.contains("criterion 1 failed"), "{content}");
}
