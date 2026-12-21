//! Contracts for keeping the disputing session that waits on its verdict.
//!
//! A session alive, recorded on the stage and holding the verdict-wait lease
//! continues with its verdict; any other live session is still retired, a
//! sibling dispute still unanswered holds the stage in adjudication, and a
//! verdict that lets the daemon finish the stage itself keeps the one that waits.
//! The kill is observed through a real stand-in process, as
//! `verdict_retirement_tests.rs` does.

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
use crate::orchestrator::terminal::launch::{session_scratch_dir, write_test_pid_identity};
use crate::test_stand_in::{orphan, require_orphan_signals, Orphan};

/// `test-stage` under adjudication, its recorded session a live stand-in
/// process, and an orchestrator tracking that session.
fn disputing_stage(work: &Path, root: &Path) -> (Session, Orphan, Orchestrator) {
    executing_stage(work);
    update_stage("test-stage", work, |stage| {
        stage.try_request_adjudication(None)
    })
    .unwrap();
    let session = recorded_session(work);
    let stand_in = orphan();
    write_test_pid_identity(work, &session, stand_in.pid()).unwrap();
    assert!(crate::process::is_process_alive(stand_in.pid()));
    assign_stage_session(work, &session.id);
    let mut orchestrator = orchestrator_for(work, root);
    orchestrator
        .active_sessions
        .insert("test-stage".to_string(), session.clone());
    (session, stand_in, orchestrator)
}

/// The session's scratch directory, created 0700 as the launch creates it.
fn scratch_dir(work: &Path, session: &Session) -> PathBuf {
    let dir = session_scratch_dir(work, &session.id).unwrap();
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)
        .unwrap();
    dir
}

/// The verdict-wait lease of `session`, held until the value drops.
fn take_lease(work: &Path, session: &Session) -> VerdictWaitLease {
    VerdictWaitLease::acquire(&scratch_dir(work, session), "test-stage", &session.id).unwrap()
}

fn write_request(work: &Path, id: u32, kind: DisputeKind) {
    let disputes_root = work.join("disputes");
    std::fs::create_dir_all(disputes_root.join("test-stage").join(id.to_string())).unwrap();
    let req = DisputeRequest {
        id,
        stage_id: "test-stage".to_string(),
        kind,
        reason: "criterion impossible".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: chrono::Utc::now(),
    };
    let yaml = crate::yaml::to_string(&req).unwrap();
    std::fs::write(
        request_file(&disputes_root, "test-stage", id),
        format!("---\n{yaml}---\n\n# Dispute test-stage/{id}\n"),
    )
    .unwrap();
}

fn write_dispute_request(work: &Path, id: u32) {
    write_request(
        work,
        id,
        DisputeKind::criterion(Default::default(), vec![0]),
    );
}

fn write_verdict_record(work: &Path, id: u32, verdict: DisputeVerdict) {
    let disputes_root = work.join("disputes");
    std::fs::create_dir_all(disputes_root.join("test-stage").join(id.to_string())).unwrap();
    let record = DisputeVerdictRecord {
        id,
        stage_id: "test-stage".to_string(),
        verdict,
        adjudicator_attempt_count: 1,
        created_at: chrono::Utc::now(),
        model: "test".to_string(),
        session_id: None,
    };
    let yaml = crate::yaml::to_string(&record).unwrap();
    std::fs::write(
        verdict_file(&disputes_root, "test-stage", id),
        format!("---\n{yaml}---\n\n# Verdict test-stage/{id}\n"),
    )
    .unwrap();
}

/// A `NeedsMoreEvidence` verdict: its apply never touches the plan.
fn write_verdict(work: &Path, id: u32) {
    let verdict = DisputeVerdict::NeedsMoreEvidence {
        questions: vec!["why?".to_string()],
    };
    write_verdict_record(work, id, verdict);
}

/// An accepted integrity dispute: the verdict that holds the stage for the
/// daemon's own completion run.
fn write_accepted_integrity_dispute(work: &Path, id: u32) {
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
    write_request(work, id, kind);
    let verdict = DisputeVerdict::Accept {
        plan_patch: PlanPatch { inner: json!({}) },
        citations: vec![Citation {
            file: "src/a.rs".to_string(),
            line: Some(4),
            excerpt: "let x = y;".to_string(),
            claim: "the disputed change is sound".to_string(),
        }],
        reasoning: "the disputed change is sound".to_string(),
    };
    write_verdict_record(work, id, verdict);
}

fn assert_applied(work: &Path, id: u32) {
    let marker = work.join(format!("disputes/test-stage/{id}/applied.marker"));
    assert!(marker.exists(), "dispute {id} must be applied");
}

#[test]
fn a_session_holding_the_lease_survives_the_verdict() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let (session, stand_in, mut orchestrator) = disputing_stage(&work, temp.path());
    write_dispute_request(&work, 1);
    write_verdict(&work, 1);
    let lease = take_lease(&work, &session);

    orchestrator.apply_pending_verdicts().unwrap();

    assert_applied(&work, 1);
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some(session.id.as_str()));
    assert!(
        crate::process::is_process_alive(stand_in.pid()),
        "the session waiting on its verdict must continue with it"
    );
    drop(lease);
}

#[test]
fn a_live_session_without_the_lease_is_retired() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let (session, stand_in, mut orchestrator) = disputing_stage(&work, temp.path());
    write_dispute_request(&work, 1);
    write_verdict(&work, 1);
    drop(take_lease(&work, &session));

    orchestrator.apply_pending_verdicts().unwrap();

    assert_applied(&work, 1);
    assert!(
        !crate::process::is_process_alive(stand_in.pid()),
        "a session that does not wait on its verdict must be retired"
    );
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session, None);
}

#[test]
fn an_unanswered_sibling_keeps_the_stage_in_adjudication() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let (session, stand_in, mut orchestrator) = disputing_stage(&work, temp.path());
    write_dispute_request(&work, 1);
    write_dispute_request(&work, 2);
    write_verdict(&work, 1);
    let lease = take_lease(&work, &session);

    orchestrator.apply_pending_verdicts().unwrap();

    assert_applied(&work, 1);
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    assert_eq!(stage.session.as_deref(), Some(session.id.as_str()));
    assert!(
        crate::process::is_process_alive(stand_in.pid()),
        "the waiting session must stay alive while dispute 2 is unanswered"
    );
    drop(lease);
}

#[test]
fn a_held_verdict_keeps_the_waiting_session() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let (session, stand_in, mut orchestrator) = disputing_stage(&work, temp.path());
    write_accepted_integrity_dispute(&work, 1);
    let lease = take_lease(&work, &session);

    orchestrator.apply_pending_verdicts().unwrap();

    assert_applied(&work, 1);
    assert!(
        crate::process::is_process_alive(stand_in.pid()),
        "the daemon's completion must keep the session that waited"
    );
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.session.as_deref(), Some(session.id.as_str()));
    assert!(matches!(
        stage.status,
        StageStatus::NeedsAdjudication | StageStatus::Executing
    ));
    drop(lease);
}
