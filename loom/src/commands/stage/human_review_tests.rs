use super::*;
use crate::fs::session_files::save_session;
use crate::host_verify::store::load_current;
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::{JobKind, JobState};
use crate::models::dispute::{dispute_dir, CriterionField, DisputeKind};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::dispute_budgets::{spent, ApprovalBaseline, MAX_DISPUTES_PER_KIND};
use crate::models::stage::AcceptanceCriterion;
use crate::native_worker::model::NativeManifest;
use crate::native_worker::model::Provider;
use crate::native_worker::store::create_invocation;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::stage_service::{handle_dispute_criteria, Response};
use crate::verify::contracts::store::{attempts_spent, spend_attempt};
use crate::verify::contracts::test_support::{contract_stage, write_test_freeze};
use crate::verify::criteria::CachePolicy;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

fn setup_stage(temp: &TempDir, status: StageStatus, review_reason: Option<&str>) -> Stage {
    let stages_dir = temp.path().join("stages");
    std::fs::create_dir_all(&stages_dir).unwrap();

    let stage = Stage {
        id: "test-stage".to_string(),
        name: "Test Stage".to_string(),
        status,
        review_reason: review_reason.map(|s| s.to_string()),
        fix_attempts: 5,
        ..Default::default()
    };

    crate::fs::stage_store::save_stage(&stage, temp.path()).unwrap();
    stage
}

#[test]
fn test_human_review_approve() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Bad criteria"));

    let work_dir = temp.path();
    let mut stage = load_stage("test-stage", work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.fix_attempts, 5);

    stage.try_approve_review().unwrap();
    stage.fix_attempts = 0;

    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.fix_attempts, 0);
    assert_eq!(stage.review_reason, None);
}

#[test]
fn test_human_review_approve_resets_an_unfrozen_stage_contract_budget() {
    let temp = TempDir::new().unwrap();
    let mut stage = contract_stage("test-stage", "writer-1");
    stage.status = StageStatus::NeedsHumanReview;
    stage.tally.freeze_refusal_disputes = 3;
    crate::fs::stage_store::save_stage(&stage, temp.path()).unwrap();
    for _ in 0..3 {
        spend_attempt(temp.path(), "test-stage").unwrap();
    }
    assert_eq!(attempts_spent(temp.path(), "test-stage").unwrap(), 3);

    handle_approve("test-stage", temp.path()).unwrap();

    assert_eq!(
        load_stage("test-stage", temp.path()).unwrap().status,
        StageStatus::Queued
    );
    assert_eq!(attempts_spent(temp.path(), "test-stage").unwrap(), 0);
    let approved = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(approved.tally.freeze_refusal_disputes, 3);
    assert_eq!(spent(&approved, &freeze_refusal_kind()), 0);
}

fn freeze_refusal_kind() -> DisputeKind {
    DisputeKind::FreezeRefusal {
        problems: Vec::new(),
    }
}

fn contract_kind() -> DisputeKind {
    DisputeKind::Contract {
        contract_ids: Vec::new(),
        replacements: Vec::new(),
    }
}

#[test]
fn approval_releases_every_dispute_budget() {
    use crate::stage_service::{file_freeze_refusal, FreezeRefusalFiling};

    let temp = TempDir::new().unwrap();
    let mut stage = contract_stage("test-stage", "old-writer");
    stage.status = StageStatus::NeedsHumanReview;
    stage.session = None;
    stage.tally.freeze_refusal_disputes = MAX_DISPUTES_PER_KIND;
    stage.tally.contract_disputes = 2;
    crate::fs::stage_store::save_stage(&stage, temp.path()).unwrap();

    handle_approve("test-stage", temp.path()).unwrap();
    let writer = Session::new_contract("test-stage");
    save_session(&writer, temp.path()).unwrap();
    update_stage("test-stage", temp.path(), |stage| {
        stage.status = StageStatus::Executing;
        stage.session = Some(writer.id);
        Ok(())
    })
    .unwrap();

    let result = file_freeze_refusal(
        temp.path(),
        "test-stage",
        vec!["freeze failed".into()],
        "fresh-refusal",
    )
    .unwrap();
    assert!(
        matches!(result, FreezeRefusalFiling::Filed(_)),
        "{result:?}"
    );
    let stage = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    assert_eq!(
        stage.tally.freeze_refusal_disputes,
        MAX_DISPUTES_PER_KIND + 1
    );
    assert_eq!(spent(&stage, &freeze_refusal_kind()), 1);
    assert_eq!(stage.tally.contract_disputes, 2);
    assert_eq!(spent(&stage, &contract_kind()), 0);
}

/// A refused transition (on-disk status no longer `NeedsHumanReview` by
/// the time the locked closure re-reads it) must not reset the budget:
/// the reset lives inside the same closure, after `try_approve_review`
/// re-validates, so its error path is never reached.
#[test]
fn test_human_review_approve_refused_transition_leaves_budget_unspent() {
    let temp = TempDir::new().unwrap();
    let mut stage = contract_stage("test-stage", "writer-1");
    // On-disk status is Completed, not NeedsHumanReview: `try_approve_review`'s
    // inner `NeedsHumanReview -> Queued` transition refuses it (Completed is
    // terminal, mirroring `test_human_review_wrong_state`).
    stage.status = StageStatus::Completed;
    crate::fs::stage_store::save_stage(&stage, temp.path()).unwrap();
    for _ in 0..3 {
        spend_attempt(temp.path(), "test-stage").unwrap();
    }
    assert_eq!(attempts_spent(temp.path(), "test-stage").unwrap(), 3);

    let result = handle_approve("test-stage", temp.path());

    assert!(result.is_err());
    assert_eq!(
        load_stage("test-stage", temp.path()).unwrap().status,
        StageStatus::Completed
    );
    assert_eq!(attempts_spent(temp.path(), "test-stage").unwrap(), 3);
}

/// Approval settles the disputes the escalation left open, so the one a
/// fresh session files next is the only live dispute of the stage.
#[test]
fn test_human_review_approve_closes_an_open_dispute() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Escalated"));
    let dispute = dispute_dir(&temp.path().join("disputes"), "test-stage", 1);
    std::fs::create_dir_all(&dispute).unwrap();

    handle_approve("test-stage", temp.path()).unwrap();

    assert!(dispute.join("closed.marker").exists());
}

#[test]
fn approval_waits_for_dispute_closure_before_requeue() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Escalated"));
    let dispute = dispute_dir(&temp.path().join("disputes"), "test-stage", 1);
    std::fs::create_dir_all(&dispute).unwrap();
    crate::orchestrator::adjudication::fail_close_once(1);

    let error = handle_approve("test-stage", temp.path()).unwrap_err();
    assert!(format!("{error:#}").contains("injected dispute closure failure"));
    assert_eq!(
        crate::fs::stage_store::load_stage("test-stage", temp.path())
            .unwrap()
            .status,
        StageStatus::NeedsHumanReview
    );
    assert!(!dispute.join("closed.marker").exists());

    handle_approve("test-stage", temp.path()).unwrap();
    assert!(dispute.join("closed.marker").exists());
}

/// A stage not awaiting review keeps its disputes open: a refused approve
/// must not settle anything.
#[test]
fn test_human_review_refused_approve_leaves_disputes_open() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::Completed, None);
    let dispute = dispute_dir(&temp.path().join("disputes"), "test-stage", 1);
    std::fs::create_dir_all(&dispute).unwrap();

    assert!(handle_approve("test-stage", temp.path()).is_err());

    assert!(!dispute.join("closed.marker").exists());
}

/// Approval queues the stage, and the executor adopts a live worker
/// session instead of spawning a fresh one, so approval refuses while one
/// is live. The test process stands in for the agent: alive throughout,
/// and nothing is left running after the test.
#[test]
fn test_human_review_approve_refuses_while_a_worker_session_is_live() {
    let temp = TempDir::new().unwrap();
    let work_dir = temp.path();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Agent live"));
    let mut worker = Session::new();
    worker.assign_to_stage("test-stage".to_string());
    worker.status = SessionStatus::Running;
    save_session(&worker, work_dir).unwrap();
    write_test_pid_identity(work_dir, &worker, std::process::id()).unwrap();

    let message = format!("{:#}", handle_approve("test-stage", work_dir).unwrap_err());
    assert!(message.contains(&worker.id), "{message}");
    assert!(
        message.contains("loom stage reset test-stage --kill-session"),
        "{message}"
    );
    let refused = load_stage("test-stage", work_dir).unwrap();
    assert_eq!(refused.status, StageStatus::NeedsHumanReview);

    // Gone, as a takedown records it.
    worker.status = SessionStatus::ContextExhausted;
    save_session(&worker, work_dir).unwrap();
    handle_approve("test-stage", work_dir).unwrap();
    let approved = load_stage("test-stage", work_dir).unwrap();
    assert_eq!(approved.status, StageStatus::Queued);
}

/// The flagless command lists the actions; approve must not read as available
/// while the same check that refuses it finds a live agent.
#[test]
fn review_status_says_approve_is_refused_while_an_agent_is_live() {
    let temp = TempDir::new().unwrap();
    let work_dir = temp.path();
    let stage = setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Agent live"));

    let free = review_status_text(&stage, work_dir);
    assert!(free.contains("--approve"), "{free}");
    assert!(!free.contains("approve is refused"), "{free}");

    let mut worker = Session::new();
    worker.assign_to_stage("test-stage".to_string());
    worker.status = SessionStatus::Running;
    save_session(&worker, work_dir).unwrap();
    write_test_pid_identity(work_dir, &worker, std::process::id()).unwrap();

    let refused = review_status_text(&stage, work_dir);
    let reason = "approve is refused for now: Stage 'test-stage' still has live worker session(s)";
    assert!(refused.contains(reason), "{refused}");
    assert!(refused.contains(&worker.id), "{refused}");
    assert!(refused.contains("--force-complete"), "{refused}");
    assert!(refused.contains("--reject"), "{refused}");
}

/// Waiting never repairs a damaged record, so the text must not tell the
/// operator that approve waits for an agent.
#[test]
fn review_status_names_a_refusal_that_waiting_does_not_clear() {
    let temp = TempDir::new().unwrap();
    let work_dir = temp.path();
    let stage = setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Which wins?"));
    let sessions = work_dir.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("session-damaged.md"), "no frontmatter").unwrap();

    let refused = review_status_text(&stage, work_dir);

    let reason = "approve is refused for now: session inventory is uncertain";
    assert!(refused.contains(reason), "{refused}");
    assert!(!refused.contains("running agent"), "{refused}");
    assert!(!refused.contains("waits"), "{refused}");
}

/// A merge resolver whose stop was not proven may still write to the
/// worktree, so approval refuses while one is live and names it.
#[test]
fn test_human_review_approve_refuses_while_a_merge_resolver_is_live() {
    let temp = TempDir::new().unwrap();
    let work_dir = temp.path();
    setup_stage(
        &temp,
        StageStatus::NeedsHumanReview,
        Some("resolver may run"),
    );
    let mut resolver = Session::new();
    resolver.session_type = crate::models::session::SessionType::Merge;
    resolver.assign_to_stage("test-stage".to_string());
    resolver.status = SessionStatus::Running;
    save_session(&resolver, work_dir).unwrap();
    write_test_pid_identity(work_dir, &resolver, std::process::id()).unwrap();

    let message = format!("{:#}", handle_approve("test-stage", work_dir).unwrap_err());

    assert!(message.contains("live merge resolver"), "{message}");
    assert!(message.contains(&resolver.id), "{message}");
    let refused = load_stage("test-stage", work_dir).unwrap();
    assert_eq!(refused.status, StageStatus::NeedsHumanReview);
}

#[test]
fn test_human_review_reject() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Bad criteria"));

    let work_dir = temp.path();
    let mut stage = load_stage("test-stage", work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);

    stage
        .try_reject_review("Not needed anymore".to_string())
        .unwrap();

    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(stage.review_reason, Some("Not needed anymore".to_string()));
}

/// A reject blocks the stage for a reason the operator gave, so a prior
/// attempt's failure record (a crash, a provision error) must not outlive
/// it and make the Blocked stage read as a crash.
#[test]
fn test_handle_reject_clears_a_prior_attempts_failure_info() {
    use crate::models::failure::{FailureInfo, FailureType};

    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Bad criteria"));
    update_stage("test-stage", temp.path(), |stage| {
        stage.failure_info = Some(FailureInfo {
            failure_type: FailureType::SessionCrash,
            detected_at: chrono::Utc::now(),
            evidence: vec!["an earlier attempt".to_string()],
        });
        Ok(())
    })
    .unwrap();

    handle_reject("test-stage", "Not needed anymore", temp.path()).unwrap();

    let rejected = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(rejected.status, StageStatus::Blocked);
    assert_eq!(rejected.close_reason.as_deref(), Some("Not needed anymore"));
    assert!(rejected.failure_info.is_none());
    let archived: Vec<(Option<FailureType>, &[String], &str)> = rejected
        .issue_history
        .iter()
        .map(|issue| {
            (
                issue.failure_type.clone(),
                issue.evidence.as_slice(),
                issue.ended_by.as_str(),
            )
        })
        .collect();
    assert_eq!(
        archived,
        [
            (
                None,
                &["Bad criteria".to_string()][..],
                "replaced by a newer review reason"
            ),
            (
                Some(FailureType::SessionCrash),
                &["an earlier attempt".to_string()][..],
                "human review rejected"
            ),
        ]
    );
}

#[test]
fn test_human_review_wrong_state() {
    // Completed is terminal: try_approve_review's inner NeedsHumanReview
    // -> Queued transition must refuse it regardless of the
    // command-level NeedsHumanReview check tested elsewhere.
    let mut stage = Stage {
        status: StageStatus::Completed,
        ..Default::default()
    };
    let result = stage.try_approve_review();
    assert!(result.is_err());
}

/// Approving a parked stage hands it to a fresh session, so the stall
/// recovery budget the previous session spent starts over.
#[test]
fn test_human_review_approve_resets_stall_recoveries() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("stalled"));
    update_stage("test-stage", temp.path(), |stage| {
        stage.stall_recoveries = 2;
        Ok(())
    })
    .unwrap();

    handle_approve("test-stage", temp.path()).unwrap();

    let approved = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(approved.status, StageStatus::Queued);
    assert_eq!(approved.stall_recoveries, 0);
}

/// An approval gives the handback cap a fresh budget but keeps the refusal:
/// the session the approval queues needs the failure text.
#[test]
fn test_human_review_approve_resets_handbacks_and_keeps_the_refusal() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Escalated"));
    crate::fs::stage_store::update_stage("test-stage", temp.path(), |stage| {
        stage.merge.handbacks = 2;
        stage.merge.handback_refusal = Some("tests failed".to_string());
        Ok(())
    })
    .unwrap();

    handle_approve("test-stage", temp.path()).unwrap();

    let stage = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(stage.merge.handbacks, 0);
    assert_eq!(
        stage.merge.handback_refusal.as_deref(),
        Some("tests failed")
    );
}

/// `evidence_rounds` has no lever of its own: the next filing zeroes it.
#[test]
fn a_filing_after_approval_starts_evidence_rounds_over() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("evidence"));
    update_stage("test-stage", temp.path(), |stage| {
        stage.tally.evidence_rounds = 4;
        stage
            .acceptance
            .push(AcceptanceCriterion::Simple("true".into()));
        Ok(())
    })
    .unwrap();

    handle_approve("test-stage", temp.path()).unwrap();
    update_stage("test-stage", temp.path(), |stage| {
        stage.status = StageStatus::CompletedWithFailures;
        Ok(())
    })
    .unwrap();
    let response = handle_dispute_criteria(
        temp.path(),
        "test-stage",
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
    let stage = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(stage.tally.evidence_rounds, 0);
}

/// Queue a host job for `test-stage`, returning its id.
fn queue_check_job(work_dir: &std::path::Path) -> String {
    let request = SubmitRequest {
        stage_id: "test-stage",
        session_id: "session-a",
        request_id: "r1",
        kind: JobKind::Check,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    let Submission::Queued(job) = submit(work_dir, &request, chrono::Utc::now()).unwrap() else {
        panic!("expected a queued job");
    };
    job.id
}

#[test]
fn approve_cancels_the_stages_host_job() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Escalated"));
    let job_id = queue_check_job(temp.path());

    handle_approve("test-stage", temp.path()).unwrap();

    let job = load_current(temp.path(), "test-stage").unwrap().unwrap();
    assert_eq!(job.id, job_id);
    assert_eq!(job.state, JobState::Cancelled);
    assert_eq!(job.detail.as_deref(), Some("stage approved"));
}

/// A refused transition writes no baseline and leaves the host job queued.
#[test]
fn a_refused_approve_writes_no_baseline_and_cancels_no_job() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::Completed, None);
    update_stage("test-stage", temp.path(), |stage| {
        stage.dispute_count = 3;
        Ok(())
    })
    .unwrap();
    queue_check_job(temp.path());

    assert!(handle_approve("test-stage", temp.path()).is_err());

    let stage = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(stage.tally.approved, ApprovalBaseline::default());
    let job = load_current(temp.path(), "test-stage").unwrap().unwrap();
    assert_eq!(job.state, JobState::Queued);
}

/// Admit a native worker for `test-stage` with no terminal event.
fn admit_native_worker(work_dir: &std::path::Path, unit: &str) {
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: "test-stage".to_string(),
        unit_id: unit.to_string(),
        invocation_id: "inv-0123456789abcdef0123456789abcdef".to_string(),
        owner_session_id: "session-1".to_string(),
        workspace_root: work_dir.to_path_buf(),
        brief_path: work_dir.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gpt-6.1-terra".to_string(),
        effort: "xhigh".to_string(),
        deadline_secs: 1500,
        created_at: chrono::Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    create_invocation(work_dir, &manifest, b"brief").expect("create invocation");
}

#[test]
fn approve_refuses_while_a_native_worker_is_admitted() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Worker live"));
    admit_native_worker(temp.path(), "approve-unit-1");

    let error = handle_approve("test-stage", temp.path()).unwrap_err();

    let message = format!("{error:#}");
    assert!(message.contains("approve-unit-1"), "{message}");
    let stage = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.tally.approved, ApprovalBaseline::default());
}

/// A frozen stage's contract respawn count stays spent, as retry leaves it.
#[test]
fn approve_leaves_a_frozen_stage_contract_budget_alone() {
    let temp = TempDir::new().unwrap();
    let mut stage = contract_stage("test-stage", "writer-1");
    stage.status = StageStatus::NeedsHumanReview;
    crate::fs::stage_store::save_stage(&stage, temp.path()).unwrap();
    for _ in 0..3 {
        spend_attempt(temp.path(), "test-stage").unwrap();
    }
    write_test_freeze(temp.path(), "test-stage", "writer-1");

    handle_approve("test-stage", temp.path()).unwrap();

    let approved = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(approved.status, StageStatus::Queued);
    assert_eq!(attempts_spent(temp.path(), "test-stage").unwrap(), 3);
}

#[test]
fn approve_releases_the_run_and_review_limits() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Run limit"));
    update_stage("test-stage", temp.path(), |stage| {
        stage.retry.failed_runs = 8;
        stage.retry.failed_runs_fingerprint = Some("abc".into());
        stage.retry.failed_runs_job = Some("job-8".into());
        Ok(())
    })
    .unwrap();
    let before = chrono::Utc::now();

    handle_approve("test-stage", temp.path()).unwrap();

    let retry = load_stage("test-stage", temp.path()).unwrap().retry;
    assert_eq!(retry.failed_runs, 0);
    assert_eq!(retry.failed_runs_fingerprint, None);
    assert_eq!(retry.failed_runs_job, None);
    assert!(retry.review_release_at.is_some_and(|at| at >= before));
}

#[test]
fn approve_lets_a_seventh_filing_through_and_keeps_the_filed_counts() {
    let temp = TempDir::new().unwrap();
    setup_stage(&temp, StageStatus::NeedsHumanReview, Some("Six filed"));
    update_stage("test-stage", temp.path(), |stage| {
        stage.dispute_count = 2;
        stage.tally.finding_disputes = 2;
        stage.tally.contract_disputes = 2;
        stage
            .acceptance
            .push(AcceptanceCriterion::Simple("make check".into()));
        Ok(())
    })
    .unwrap();

    handle_approve("test-stage", temp.path()).unwrap();
    update_stage("test-stage", temp.path(), |stage| {
        stage.status = StageStatus::CompletedWithFailures;
        Ok(())
    })
    .unwrap();
    let response = handle_dispute_criteria(
        temp.path(),
        "test-stage",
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
    let stage = load_stage("test-stage", temp.path()).unwrap();
    assert_eq!(stage.dispute_count, 3);
    assert_eq!(stage.tally.finding_disputes, 2);
    assert_eq!(stage.tally.contract_disputes, 2);
}

#[path = "human_review_identityless_tests.rs"]
mod identityless_tests;
