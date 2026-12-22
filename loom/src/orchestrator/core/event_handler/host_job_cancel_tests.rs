//! A stage takedown cancels the stage's host job: driven through the takedown
//! helper itself, and through a hung-session recovery, which reaches it by
//! `begin_handoff` and the handoff's takedown as every handoff path does.

use std::path::Path;

use chrono::Utc;

use super::recover_hung_tests::{report, stalled_stage, ESCALATING_SILENCE_SECS};
use super::takedown_jobs::HostJobs;
use super::tests::{executing_stage, handoff_work_dir, orchestrator_for};
use crate::host_verify::store::{load_current, save_current};
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::{new_job_id, test_jobs, JobKind, JobRecord, JobState};
use crate::models::session::SessionExitReason;
use crate::test_stand_in::require_orphan_signals;
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "test-stage";

#[test]
fn taking_down_a_stages_agents_cancels_its_waiting_check_too() {
    use crate::host_verify::store::{load_job_record, load_pending};
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    executing_stage(&work);
    let job = queue_check(&work);
    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: &job.session_id,
        request_id: "r2",
        kind: JobKind::Check,
        head: &job.head,
        tree_digest: &job.tree_digest,
        cache: CachePolicy::Refresh,
        criteria: None,
    };
    let waiting = match submit(&work, &request, Utc::now()).unwrap() {
        Submission::Waiting { pending, .. } => pending,
        other => panic!("expected a waiting job, got {other:?}"),
    };
    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator
        .take_down_agents(STAGE, Vec::new(), SessionExitReason::Replaced)
        .unwrap();
    assert_cancelled_by_takedown(&work, &job);
    let waiting = load_job_record(&work, STAGE, &waiting.id).unwrap().unwrap();
    assert_eq!(waiting.state, JobState::Cancelled);
    assert_eq!(waiting.detail.as_deref(), Some("stage agents taken down"));
    assert_eq!(load_pending(&work, STAGE).unwrap(), None);
}

fn queue_check(work: &Path) -> JobRecord {
    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: "session-a",
        request_id: "r1",
        kind: JobKind::Check,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    // Queued long past any job deadline, so the job no longer holds the
    // stage's stall escalation (common.md 4.5) and recovery runs.
    match submit(work, &request, Utc::now() - chrono::Duration::days(30)).unwrap() {
        Submission::Queued(record) => record,
        other => panic!("expected a queued job, got {other:?}"),
    }
}

fn assert_cancelled_by_takedown(work: &Path, job: &JobRecord) {
    let current = load_current(work, STAGE)
        .unwrap()
        .expect("a current record");
    assert_eq!(current.id, job.id);
    assert_eq!(current.state, JobState::Cancelled);
    assert_eq!(current.detail.as_deref(), Some("stage agents taken down"));
}

#[test]
fn taking_down_a_stages_agents_cancels_its_host_job() {
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    executing_stage(&work);
    let job = queue_check(&work);
    let mut orchestrator = orchestrator_for(&work, temp.path());

    let survivors = orchestrator
        .take_down_agents(STAGE, Vec::new(), SessionExitReason::Replaced)
        .unwrap();

    assert!(survivors.is_empty());
    assert_cancelled_by_takedown(&work, &job);
}

/// Save one queued and one running test job of the stage; returns their ids.
fn save_test_jobs(work: &Path, job: &JobRecord) -> Vec<String> {
    [JobState::Queued, JobState::Running]
        .into_iter()
        .map(|state| {
            let record = JobRecord {
                id: new_job_id(),
                session_id: String::new(),
                kind: JobKind::Test,
                head: String::new(),
                tree_digest: String::new(),
                state,
                requests: Vec::new(),
                ..job.clone()
            };
            test_jobs::save_record(work, &record).unwrap();
            record.id
        })
        .collect()
}

fn assert_test_jobs_cancelled(work: &Path, ids: &[String]) {
    for id in ids {
        let record = test_jobs::load_record(work, STAGE, id).unwrap().unwrap();
        assert_eq!(record.state, JobState::Cancelled);
        assert_eq!(record.detail.as_deref(), Some("stage agents taken down"));
    }
}

#[test]
fn a_takedown_cancels_the_stages_test_jobs() {
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    executing_stage(&work);
    let job = queue_check(&work);
    let tests = save_test_jobs(&work, &job);
    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator
        .take_down_agents(STAGE, Vec::new(), SessionExitReason::Replaced)
        .unwrap();
    assert_cancelled_by_takedown(&work, &job);
    assert_test_jobs_cancelled(&work, &tests);

    let completion = JobRecord {
        id: new_job_id(),
        kind: JobKind::VerdictComplete,
        state: JobState::Running,
        ..job
    };
    save_current(&work, &completion).unwrap();
    let tests = save_test_jobs(&work, &completion);
    orchestrator.cancel_host_job(STAGE, HostJobs::KeepVerdictCompletion);
    assert_test_jobs_cancelled(&work, &tests);
    let current = load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.id, completion.id);
    assert_eq!(current.state, JobState::Running);
}

#[test]
fn recovering_a_hung_session_cancels_its_stages_host_job() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let (session, agent_stand_in) = stalled_stage(&work);
    let agent_pid = agent_stand_in.pid();
    let job = queue_check(&work);
    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.graph.mark_executing(STAGE).unwrap();
    orchestrator
        .active_sessions
        .insert(STAGE.to_string(), session.clone());

    orchestrator
        .on_session_hung(report(&session.id, ESCALATING_SILENCE_SECS))
        .unwrap();

    assert!(
        !crate::process::is_process_alive(agent_pid),
        "the hung agent must be taken down"
    );
    assert_cancelled_by_takedown(&work, &job);
}
