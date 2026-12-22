//! Regression tests for retiring a stage that ended: its untracked session and its test jobs.

use std::path::Path;
use std::time::Duration;

use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::save_stage;
use crate::host_verify::runner::{HostJobRunner, RunnerConfig};
use crate::host_verify::test_jobs::{load_record, save_record, save_request, TestRequest};
use crate::host_verify::{new_job_id, JobKind, JobRecord, JobState};
use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::ExecutionGraph;
use crate::test_stand_in::{orphan, require_orphan_signals};
use crate::verify::criteria::CachePolicy;

use super::Orchestrator;

/// The merged, finished knowledge stage `test-stage` naming `session_id`.
fn save_stage_naming(work_dir: &Path, session_id: &str) {
    let mut stage = Stage::new("test-stage".to_string(), None);
    stage.id = "test-stage".to_string();
    stage.status = StageStatus::Completed;
    stage.stage_type = StageType::Knowledge;
    stage.merged = true;
    stage.session = Some(session_id.to_string());
    save_stage(&stage, work_dir).unwrap();
}

fn orchestrator_in(repo_root: &Path, work_dir: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        kill_confirm_timeout: Duration::from_millis(300),
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

#[test]
fn a_completed_stage_kills_the_untracked_session_it_names() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();

    let mut session = Session::new();
    session.assign_to_stage("test-stage".to_string());
    session.status = SessionStatus::Running;
    save_session(&session, &work_dir).unwrap();
    let signals_dir = work_dir.join("signals");
    std::fs::create_dir_all(&signals_dir).unwrap();
    let signal = signals_dir.join(format!("{}.md", session.id));
    std::fs::write(&signal, "signal").unwrap();

    let stand_in = orphan();
    write_test_pid_identity(&work_dir, &session, stand_in.pid()).unwrap();
    assert!(crate::process::is_process_alive(stand_in.pid()));

    save_stage_naming(&work_dir, &session.id);
    let mut orchestrator = orchestrator_in(temp.path(), &work_dir);
    assert!(!orchestrator.active_sessions.contains_key("test-stage"));

    orchestrator.handle_stage_completed("test-stage").unwrap();

    assert!(
        orchestrator
            .backend
            .wait_session_gone(&session, Duration::from_secs(2))
            .unwrap(),
        "the untracked session process must be gone after stage completion"
    );
    assert!(!signal.exists());
    let recorded = load_session_exact(&work_dir, &session.id).unwrap().unwrap();
    assert_eq!(
        (recorded.status, recorded.exit_reason),
        (SessionStatus::Completed, Some(SessionExitReason::Completed))
    );
}

/// A test job of `test-stage` in `state`, as the drain queues one.
fn saved_test_job(work_dir: &Path, state: JobState) -> String {
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: "test-stage".to_string(),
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
        queued_at: chrono::Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    };
    save_record(work_dir, &record).unwrap();
    record.id
}

#[test]
fn a_completed_stage_cancels_its_test_jobs() {
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();
    save_stage_naming(&work_dir, "session-gone");
    let jobs = [JobState::Queued, JobState::Running].map(|state| saved_test_job(&work_dir, state));

    let mut orchestrator = orchestrator_in(temp.path(), &work_dir);
    orchestrator.handle_stage_completed("test-stage").unwrap();

    for id in jobs {
        let record = load_record(&work_dir, "test-stage", &id).unwrap().unwrap();
        assert_eq!(record.state, JobState::Cancelled);
    }
}

/// Queue a long test command of `test-stage` and tick until the runner holds its child.
fn start_test_child(orchestrator: &mut Orchestrator, work_dir: &Path) -> u32 {
    let config = RunnerConfig {
        program: "/bin/sh".into(),
        args_prefix: vec!["-c".into(), "exec sleep 600".into(), "sh".into()],
    };
    orchestrator.set_host_job_runner(HostJobRunner::new(work_dir.to_path_buf(), config));
    let id = saved_test_job(work_dir, JobState::Queued);
    let request = TestRequest {
        stage_id: "test-stage".into(),
        command: "true".into(),
        dir: ".".into(),
        timeout_secs: 600,
        tag: None,
        exclusive: false,
    };
    save_request(work_dir, "test-stage", &id, &request).unwrap();
    orchestrator.tick_host_jobs();
    let record = load_record(work_dir, "test-stage", &id).unwrap().unwrap();
    assert_eq!(record.state, JobState::Running, "{record:?}");
    record.pid.expect("a started child")
}

#[test]
fn a_completed_stage_ends_the_test_child_the_runner_holds() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();
    save_stage_naming(&work_dir, "session-gone");
    let mut orchestrator = orchestrator_in(temp.path(), &work_dir);
    let pid = start_test_child(&mut orchestrator, &work_dir);
    assert!(crate::process::is_process_alive(pid));

    orchestrator.handle_stage_completed("test-stage").unwrap();

    assert!(
        !crate::process::is_process_alive(pid),
        "the held child must be ended before the merge"
    );
}

#[test]
fn a_completed_stage_kills_a_writer_that_outlived_its_retirement() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();

    let mut writer = Session::new();
    writer.session_type = SessionType::Contract;
    writer.assign_to_stage("test-stage".to_string());
    writer.status = SessionStatus::Running;
    save_session(&writer, &work_dir).unwrap();
    let signals_dir = work_dir.join("signals");
    std::fs::create_dir_all(&signals_dir).unwrap();
    let signal = signals_dir.join(format!("{}.md", writer.id));
    std::fs::write(&signal, "signal").unwrap();

    let stand_in = orphan();
    write_test_pid_identity(&work_dir, &writer, stand_in.pid()).unwrap();
    assert!(crate::process::is_process_alive(stand_in.pid()));

    save_stage_naming(&work_dir, "session-gone");
    let mut orchestrator = orchestrator_in(temp.path(), &work_dir);
    orchestrator
        .contract_sessions
        .insert("test-stage".to_string(), writer.clone());

    orchestrator.handle_stage_completed("test-stage").unwrap();

    assert!(
        orchestrator
            .backend
            .wait_session_gone(&writer, Duration::from_secs(2))
            .unwrap(),
        "the lingering contract writer process must be gone after stage completion"
    );
    assert!(!orchestrator.contract_sessions.contains_key("test-stage"));
    assert!(!signal.exists());
}
