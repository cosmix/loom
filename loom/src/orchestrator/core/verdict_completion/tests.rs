//! The sweep's error path: a plan v2 stage whose completion cannot be
//! submitted is handed back to a fresh session with the error as its failure.
//! Then the operator's hold, the job that decides a held stage, and the
//! stage admission lock that `loom stage reset` holds.

use super::*;
use crate::fs::stage_store::{create_stage, load_stage, update_stage};
use crate::host_verify::apply::{apply_finished, Applied};
use crate::host_verify::store::load_current;
use crate::host_verify::submit::{cancel, submit, Submission, SubmitRequest};
use crate::host_verify::verdict_complete::{STAGE_BOUND_SESSION, VERDICT_REQUEST_ID};
use crate::host_verify::{JobKind, JobRecord, JobState};
use crate::models::dispute::{
    dispute_dir, request_file, verdict_file, Citation, DisputeKind, DisputeRequest, DisputeVerdict,
    DisputeVerdictRecord, PlanPatch,
};
use crate::models::integrity::{EventKind, IntegrityEvent};
use crate::models::stage::{StageStatus, StageType};
use crate::orchestrator::adjudication::{feedback::read_feedback, AdjudicatorRegistry};
use crate::orchestrator::core::OrchestratorConfig;
use crate::plan::ExecutionGraph;
use crate::verify::criteria::CachePolicy;

#[test]
fn a_submission_error_hands_the_stage_back_with_the_error_as_its_failure() {
    let temp = tempfile::TempDir::new().unwrap();
    let work = temp.path().join(".loom/work");
    std::fs::create_dir_all(&work).unwrap();
    let stage = Stage {
        id: "test-stage".to_string(),
        name: "Test Stage".to_string(),
        status: StageStatus::Executing,
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    create_stage(&stage, &work).unwrap();
    update_stage("test-stage", &work, |s| s.try_request_adjudication(None)).unwrap();
    // An unreadable job record makes the submission fail before any run exists.
    let jobs = work.join("verification").join("test-stage");
    std::fs::create_dir_all(&jobs).unwrap();
    std::fs::write(jobs.join("current.json"), "{ not json").unwrap();
    let config = OrchestratorConfig {
        work_dir: work.clone(),
        repo_root: temp.path().to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    let mut orchestrator =
        Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap();

    orchestrator.start_verdict_completions();

    assert_eq!(
        load_stage("test-stage", &work).unwrap().status,
        StageStatus::Queued
    );
    let feedback = read_feedback(&work, "test-stage").unwrap().unwrap();
    assert!(
        feedback.contains("malformed verification/test-stage/current.json"),
        "the feedback must list the submission error: {feedback}"
    );
}

const STAGE_ID: &str = "test-stage";

/// A plan v2 stage a verdict left held (`NeedsAdjudication`, no session, no
/// open dispute), held by the operator too when `operator_hold`, with an
/// orchestrator over its state root.
fn verdict_held(operator_hold: bool) -> (tempfile::TempDir, std::path::PathBuf, Orchestrator) {
    let temp = tempfile::TempDir::new().unwrap();
    let work = temp.path().join(".loom/work");
    std::fs::create_dir_all(&work).unwrap();
    let stage = Stage {
        id: STAGE_ID.to_string(),
        name: "Test Stage".to_string(),
        status: StageStatus::Executing,
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    create_stage(&stage, &work).unwrap();
    update_stage(STAGE_ID, &work, |s| {
        s.try_request_adjudication(None)?;
        s.held = operator_hold;
        Ok(())
    })
    .unwrap();
    let config = OrchestratorConfig {
        work_dir: work.clone(),
        repo_root: temp.path().to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    let orchestrator =
        Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap();
    (temp, work, orchestrator)
}

/// Queue the stage's VerdictComplete job as the sweep does.
pub(in crate::orchestrator::core) fn queue_verdict_job(work: &Path) -> JobRecord {
    let request = SubmitRequest {
        stage_id: STAGE_ID,
        session_id: STAGE_BOUND_SESSION,
        request_id: VERDICT_REQUEST_ID,
        kind: JobKind::VerdictComplete,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    match submit(work, &request, Utc::now()).unwrap() {
        Submission::Queued(record) => record,
        other => panic!("expected a queued job, got {other:?}"),
    }
}

pub(in crate::orchestrator::core) fn write_accepted_integrity_dispute(work: &Path) {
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
    let request = DisputeRequest {
        id: 1,
        stage_id: STAGE_ID.to_string(),
        kind: DisputeKind::Integrity {
            event_ids: vec![event.id.clone()],
            evidence: vec![event],
        },
        reason: "the removed assertions were redundant".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: Utc::now(),
    };
    let record = DisputeVerdictRecord {
        id: request.id,
        stage_id: request.stage_id.clone(),
        verdict: DisputeVerdict::Accept {
            plan_patch: PlanPatch {
                inner: serde_json::json!({}),
            },
            citations: vec![Citation {
                file: "src/a.rs".to_string(),
                line: Some(4),
                excerpt: "let x = y;".to_string(),
                claim: "the disputed change is sound".to_string(),
            }],
            reasoning: "the disputed change is sound".to_string(),
        },
        adjudicator_attempt_count: 1,
        created_at: Utc::now(),
        model: "test".to_string(),
        session_id: None,
    };
    let disputes = work.join("disputes");
    std::fs::create_dir_all(dispute_dir(&disputes, STAGE_ID, 1)).unwrap();
    write_frontmatter(request_file(&disputes, STAGE_ID, 1), &request);
    write_frontmatter(verdict_file(&disputes, STAGE_ID, 1), &record);
}

fn write_frontmatter(path: std::path::PathBuf, record: &impl serde::Serialize) {
    let yaml = crate::yaml::to_string(record).unwrap();
    std::fs::write(path, format!("---\n{yaml}---\n")).unwrap();
}

#[test]
fn an_unstartable_completion_resumes_the_waiting_session() {
    let (_temp, work, _) = verdict_held(false);
    update_stage(STAGE_ID, &work, |stage| {
        stage.session = Some("session-waiting".to_string());
        Ok(())
    })
    .unwrap();
    write_accepted_integrity_dispute(&work);
    AdjudicatorRegistry::new()
        .apply_verdict(&work, STAGE_ID, 1)
        .unwrap();
    let held = load_stage(STAGE_ID, &work).unwrap();
    assert_eq!(held.status, StageStatus::NeedsAdjudication);

    start_verdict_completion(&work, STAGE_ID);

    let stage = load_stage(STAGE_ID, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some("session-waiting"));
    let feedback = read_feedback(&work, STAGE_ID).unwrap().unwrap();
    assert!(
        feedback.contains("no `loom stage complete` request"),
        "{feedback}"
    );
}

#[test]
fn an_operator_held_stage_goes_back_to_the_queue_and_stays_held() {
    let (_temp, work, mut orchestrator) = verdict_held(true);

    orchestrator.start_verdict_completions();

    let stage = load_stage(STAGE_ID, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(stage.held, "the hand-back keeps the operator's hold");
    let feedback = read_feedback(&work, STAGE_ID).unwrap().unwrap();
    assert!(feedback.contains("it is on hold, so loom does not run its completion"));
}

#[test]
fn an_operator_held_stage_waits_for_the_job_that_decides_it() {
    let (_temp, work, mut orchestrator) = verdict_held(true);
    let job = queue_verdict_job(&work);

    orchestrator.start_verdict_completions();

    // The job's child may still run in the worktree: no fresh session yet.
    assert_eq!(
        load_stage(STAGE_ID, &work).unwrap().status,
        StageStatus::NeedsAdjudication
    );
    let current = load_current(&work, STAGE_ID).unwrap().unwrap();
    assert_eq!(
        (current.id.as_str(), current.state),
        (job.id.as_str(), JobState::Queued)
    );

    let cancelled = cancel(&work, STAGE_ID, "the job ended").unwrap().unwrap();
    let applied = apply_finished(&work, &cancelled).unwrap();
    assert!(matches!(applied, Applied::Ignored(_)), "{applied:?}");
    orchestrator.start_verdict_completions();

    let stage = load_stage(STAGE_ID, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(stage.held);
}

#[test]
fn a_stage_whose_admission_lock_is_held_waits_for_the_next_sweep() {
    let (_temp, work, mut orchestrator) = verdict_held(true);
    // `loom stage reset` holds this lock through its state write and cancel.
    let reset = crate::fs::stage_admission::lock(&work, STAGE_ID).unwrap();

    orchestrator.start_verdict_completions();

    assert_eq!(
        load_stage(STAGE_ID, &work).unwrap().status,
        StageStatus::NeedsAdjudication
    );
    drop(reset);
    orchestrator.start_verdict_completions();
    assert_eq!(
        load_stage(STAGE_ID, &work).unwrap().status,
        StageStatus::Queued
    );
}
