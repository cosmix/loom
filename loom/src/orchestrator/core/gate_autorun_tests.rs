//! Tests for daemon-driven gate autorun (`gate_autorun`).

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use serial_test::serial;

use super::{autorun_stage, AutorunOutcome};
use crate::fs::stage_store::update_stage;
use crate::host_verify::digest::tree_digest;
use crate::host_verify::results::contract_failed;
use crate::host_verify::store;
use crate::host_verify::submit::quiet::{load_autorun_marker, AUTORUN_REQUEST_PREFIX};
use crate::host_verify::submit::recorded::{note_gate_inputs, remember_run};
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::tests_complete_support::{Fixture, SESSION, STAGE};
use crate::host_verify::{new_job_id, test_jobs, JobKind, JobRecord, JobResult, JobState};
use crate::models::stage::StageType;
use crate::plan::schema::ContractSpec;
use crate::subagent_lifecycle::{
    LifecycleProducer, LifecycleRecord, LifecycleState, WorkerIdentity, LIFECYCLE_VERSION,
};
use crate::verify::criteria::CachePolicy;

fn t0() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-09-14T10:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn ledger_dir(work: &Path) -> PathBuf {
    let dir = work.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn append(path: &Path, row: &serde_json::Value) {
    let mut text = fs::read_to_string(path).unwrap_or_default();
    text.push_str(&format!("{row}\n"));
    fs::write(path, text).unwrap();
}

fn start_at(work: &Path, (agent_type, agent_id, session): (&str, &str, &str), ts: &str) {
    let row = json!({
        "stage_id": STAGE,
        "loom_session_id": session,
        "parent_session_id": "parent",
        "agent_id": agent_id,
        "agent_type": agent_type,
        "ts": ts,
    });
    append(&ledger_dir(work).join("starts.jsonl"), &row);
}

fn stop_row(agent_id: &str, parent: &str, observed_at: DateTime<Utc>) -> serde_json::Value {
    let record = LifecycleRecord {
        version: LIFECYCLE_VERSION,
        event_id: format!("sha256:{agent_id}:{parent}:{}", observed_at.timestamp()),
        producer: LifecycleProducer::ClaudeSubagentStop,
        identity: WorkerIdentity::ClaudeSubagent {
            stage_id: STAGE.to_string(),
            loom_session_id: SESSION.to_string(),
            parent_session_id: parent.to_string(),
            agent_id: agent_id.to_string(),
            agent_type: "loom-software-engineer".to_string(),
            transcript_path: PathBuf::from("transcript.jsonl"),
        },
        observed_at,
        state: LifecycleState::Completed,
        evidence: json!({}),
    };
    serde_json::to_value(record).unwrap()
}

fn stop_at(work: &Path, agent_id: &str, observed_at: DateTime<Utc>) {
    let row = stop_row(agent_id, "parent", observed_at);
    append(&ledger_dir(work).join("lifecycle.jsonl"), &row);
}

fn return_engineer(fx: &Fixture, agent_id: &str, start_ts: &str, stop_ts: DateTime<Utc>) {
    start_at(
        &fx.work_dir,
        ("loom-software-engineer", agent_id, SESSION),
        start_ts,
    );
    stop_at(&fx.work_dir, agent_id, stop_ts);
}

fn run_at(fx: &Fixture, now: DateTime<Utc>) -> AutorunOutcome {
    autorun_stage(&fx.work_dir, &fx.repo, STAGE, SESSION, now).unwrap()
}

fn settle_and_run(fx: &Fixture, base: DateTime<Utc>) -> AutorunOutcome {
    assert_eq!(run_at(fx, base), AutorunOutcome::Idle);
    run_at(fx, base + Duration::seconds(91))
}

fn submit_quiet_engineer(fx: &Fixture, base: DateTime<Utc>) -> String {
    return_engineer(
        fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    fs::write(fx.worktree.join("change.txt"), "changed\n").unwrap();
    match settle_and_run(fx, base) {
        AutorunOutcome::Submitted(id) => id,
        other => panic!("expected Submitted, got {other:?}"),
    }
}

#[test]
#[serial]
fn a_returned_writer_gets_one_full_check() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    let id = submit_quiet_engineer(&fx, base);

    let mut job = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(job.id, id);
    assert_eq!(job.kind, JobKind::Check);
    assert_eq!(job.criteria, None);
    assert_eq!(job.session_id, SESSION);
    assert_eq!(job.requests.len(), 1);
    assert!(job.requests[0].starts_with(AUTORUN_REQUEST_PREFIX));

    assert_eq!(
        run_at(&fx, base + Duration::seconds(95)),
        AutorunOutcome::Idle
    );

    job.state = JobState::Passed;
    job.finished_at = Some(base + Duration::seconds(100));
    store::save_current(&fx.work_dir, &job).unwrap();
    assert_eq!(
        run_at(&fx, base + Duration::seconds(105)),
        AutorunOutcome::Idle
    );
}

#[test]
#[serial]
fn a_writer_out_submits_nothing() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    start_at(
        &fx.work_dir,
        ("loom-software-engineer", "e1", SESSION),
        "2026-09-14T09:59:00Z",
    );
    assert_eq!(settle_and_run(&fx, base), AutorunOutcome::Idle);
    assert!(store::load_current(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
#[serial]
fn a_writer_starting_cancels_the_daemon_check() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    let id = submit_quiet_engineer(&fx, base);

    start_at(
        &fx.work_dir,
        ("loom-software-engineer", "e2", SESSION),
        "2026-09-14T10:01:35Z",
    );
    assert_eq!(
        run_at(&fx, base + Duration::seconds(96)),
        AutorunOutcome::Cancelled(id)
    );
    let job = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(job.state, JobState::Cancelled);
}

#[test]
#[serial]
fn a_session_joined_check_is_not_cancelled() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    submit_quiet_engineer(&fx, base);

    let mut job = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    job.requests.push("r1".to_string());
    store::save_current(&fx.work_dir, &job).unwrap();

    start_at(
        &fx.work_dir,
        ("loom-software-engineer", "e2", SESSION),
        "2026-09-14T10:01:35Z",
    );
    assert_eq!(
        run_at(&fx, base + Duration::seconds(96)),
        AutorunOutcome::Idle
    );
    let current = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(current.state, JobState::Queued);
}

/// A full check of the fixture's tree that passed at `base` and is remembered.
fn remembered_full_check(fx: &Fixture, base: DateTime<Utc>) -> JobRecord {
    let head = fx.head();
    let digest = tree_digest(&fx.worktree).unwrap();
    let req = SubmitRequest {
        stage_id: STAGE,
        session_id: SESSION,
        request_id: "r1",
        kind: JobKind::Check,
        head: &head,
        tree_digest: &digest,
        cache: CachePolicy::Use,
        criteria: None,
    };
    let Submission::Queued(mut record) = submit(&fx.work_dir, &req, base).unwrap() else {
        panic!("expected queued job");
    };
    note_gate_inputs(&fx.work_dir, &record);
    record.state = JobState::Passed;
    record.started_at = Some(base);
    record.finished_at = Some(base);
    store::save_current(&fx.work_dir, &record).unwrap();
    let result = JobResult {
        job_id: record.id.clone(),
        head,
        passed: true,
        criteria: Vec::new(),
        error: None,
        policy_hash: None,
    };
    store::save_result(&fx.work_dir, STAGE, &result).unwrap();
    remember_run(&fx.work_dir, &record).unwrap();
    record
}

#[test]
#[serial]
fn a_contract_failure_after_the_last_full_check_has_the_tree_checked_again() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    let checked = remembered_full_check(&fx, base);
    let failed = JobRecord {
        submission_order: checked.submission_order + 1,
        ..checked
    };
    contract_failed(&fx.work_dir, &failed, Some("a")).unwrap();

    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    assert!(matches!(
        settle_and_run(&fx, base),
        AutorunOutcome::Submitted(_)
    ));
}

#[test]
#[serial]
fn a_tree_already_checked_is_not_checked_again() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    let record = remembered_full_check(&fx, base);

    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    assert_eq!(settle_and_run(&fx, base), AutorunOutcome::AlreadyChecked);
    let current = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(current.id, record.id);
    let marker = load_autorun_marker(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(marker.job_id, None);
}

#[test]
#[serial]
fn an_integration_verify_session_gets_its_check_without_workers() {
    let fx = Fixture::new(StageType::IntegrationVerify, 2);
    let outcome = settle_and_run(&fx, t0());
    assert!(matches!(outcome, AutorunOutcome::Submitted(_)));
}

#[test]
#[serial]
fn a_standard_stage_without_writers_gets_nothing() {
    let fx = Fixture::new(StageType::Standard, 2);
    assert_eq!(settle_and_run(&fx, t0()), AutorunOutcome::Idle);
    assert!(store::load_current(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
#[serial]
fn a_stage_writing_its_contracts_gets_nothing() {
    let fx = Fixture::new(StageType::Standard, 2);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.contracts.push(ContractSpec {
            id: "c1".to_string(),
            file: "tests/c1.rs".to_string(),
            test: None,
            runner: None,
            cwd: None,
            scenario: "setup".to_string(),
            rejects: "wrong".to_string(),
        });
        Ok(())
    })
    .unwrap();
    let base = t0();
    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    fs::write(fx.worktree.join("change.txt"), "changed\n").unwrap();
    assert_eq!(settle_and_run(&fx, base), AutorunOutcome::Idle);
    assert!(store::load_current(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
#[serial]
fn the_gate_waits_the_quiet_period_after_the_last_return() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    fs::write(fx.worktree.join("change.txt"), "changed\n").unwrap();

    assert_eq!(run_at(&fx, base), AutorunOutcome::Idle);
    assert_eq!(
        run_at(&fx, base + Duration::seconds(89)),
        AutorunOutcome::Idle
    );
    assert!(matches!(
        run_at(&fx, base + Duration::seconds(91)),
        AutorunOutcome::Submitted(_)
    ));
}

#[test]
#[serial]
fn a_writer_starting_inside_the_quiet_period_restarts_it() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    fs::write(fx.worktree.join("change.txt"), "changed\n").unwrap();

    assert_eq!(run_at(&fx, base), AutorunOutcome::Idle);
    return_engineer(
        &fx,
        "e2",
        "2026-09-14T10:00:55Z",
        base + Duration::seconds(60),
    );
    assert_eq!(
        run_at(&fx, base + Duration::seconds(61)),
        AutorunOutcome::Idle
    );
    assert_eq!(
        run_at(&fx, base + Duration::seconds(91)),
        AutorunOutcome::Idle
    );
    assert!(matches!(
        run_at(&fx, base + Duration::seconds(152)),
        AutorunOutcome::Submitted(_)
    ));
}

#[test]
#[serial]
fn an_interrupted_autorun_is_submitted_again() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    let first_id = submit_quiet_engineer(&fx, base);

    let mut job = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    job.state = JobState::Interrupted;
    job.finished_at = Some(base + Duration::seconds(95));
    store::save_current(&fx.work_dir, &job).unwrap();

    match run_at(&fx, base + Duration::seconds(96)) {
        AutorunOutcome::Submitted(second_id) => assert_ne!(second_id, first_id),
        other => panic!("expected Submitted, got {other:?}"),
    }
}

#[test]
#[serial]
fn an_own_cancelled_autorun_is_submitted_again_but_a_joined_one_is_not() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    let first_id = submit_quiet_engineer(&fx, base);

    let mut job = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    job.state = JobState::Cancelled;
    job.finished_at = Some(base + Duration::seconds(95));
    store::save_current(&fx.work_dir, &job).unwrap();

    let second_id = match run_at(&fx, base + Duration::seconds(96)) {
        AutorunOutcome::Submitted(id) => id,
        other => panic!("expected Submitted after own cancel, got {other:?}"),
    };
    assert_ne!(second_id, first_id);

    let mut joined = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    joined.requests.push("r1".to_string());
    joined.state = JobState::Cancelled;
    joined.finished_at = Some(base + Duration::seconds(100));
    store::save_current(&fx.work_dir, &joined).unwrap();

    assert_eq!(
        run_at(&fx, base + Duration::seconds(105)),
        AutorunOutcome::Idle
    );
}

#[test]
#[serial]
fn a_stage_of_another_session_gets_nothing() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    fs::write(fx.worktree.join("change.txt"), "changed\n").unwrap();

    assert_eq!(
        autorun_stage(&fx.work_dir, &fx.repo, STAGE, "session-b", base).unwrap(),
        AutorunOutcome::Idle
    );
    assert_eq!(
        autorun_stage(
            &fx.work_dir,
            &fx.repo,
            STAGE,
            "session-b",
            base + Duration::seconds(91),
        )
        .unwrap(),
        AutorunOutcome::Idle
    );
}

fn save_test_job(fx: &Fixture, id: &str, state: JobState) {
    let record = JobRecord {
        id: id.to_string(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: Vec::new(),
        queued_at: t0(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    };
    test_jobs::save_record(&fx.work_dir, &record).unwrap();
}

#[test]
#[serial]
fn a_live_test_job_defers_the_automatic_check() {
    let fx = Fixture::new(StageType::Standard, 2);
    let base = t0();
    return_engineer(
        &fx,
        "e1",
        "2026-09-14T09:59:00Z",
        base - Duration::seconds(10),
    );
    fs::write(fx.worktree.join("change.txt"), "changed\n").unwrap();
    let job = new_job_id();
    save_test_job(&fx, &job, JobState::Queued);
    assert_eq!(settle_and_run(&fx, base), AutorunOutcome::Idle);
    save_test_job(&fx, &job, JobState::Running);
    let while_running = run_at(&fx, base + Duration::seconds(95));
    assert_eq!(while_running, AutorunOutcome::Idle);
    assert!(store::load_current(&fx.work_dir, STAGE).unwrap().is_none());
    assert!(load_autorun_marker(&fx.work_dir, STAGE).unwrap().is_none());

    save_test_job(&fx, &job, JobState::Passed);
    assert!(matches!(
        run_at(&fx, base + Duration::seconds(100)),
        AutorunOutcome::Submitted(_)
    ));
}
