//! Tests for the contract writer that runs beside a v2 stage session.
//!
//! Manual mode writes session records and signals without launching a terminal.
//! The retirement tests use real processes to observe which agent is killed.

use std::path::Path;

use serial_test::serial;

use super::super::tests::{create_test_graph, handoff_work_dir, orchestrator_for, write_pid_file};
use super::*;
use crate::fs::session_files::{enumerate_sessions, save_session};
use crate::fs::stage_store::{create_stage, load_stage};
use crate::host_verify::store::load_current;
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::{new_job_id, test_jobs, JobKind, JobRecord, JobState};
use crate::models::stage::StageType;
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::test_stand_in::{orphan, require_orphan_signals};
use crate::verify::contracts::store::attempts_spent;
use crate::verify::contracts::test_support::{contract, contract_worktree, write_test_freeze};
use crate::verify::criteria::CachePolicy;

/// Points `LOOM_HOOKS_DIR` at an existing directory for the test and restores
/// the previous value on drop, panics included. A spawn refuses a host with
/// no hooks directory, and the ambient `~/.claude/hooks/loom` is absent on CI.
struct HooksDirGuard {
    _dir: tempfile::TempDir,
    original: Option<std::ffi::OsString>,
}

impl HooksDirGuard {
    fn install() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let original = std::env::var_os("LOOM_HOOKS_DIR");
        std::env::set_var("LOOM_HOOKS_DIR", dir.path());
        Self {
            _dir: dir,
            original,
        }
    }
}

impl Drop for HooksDirGuard {
    fn drop(&mut self) {
        match &self.original {
            Some(value) => std::env::set_var("LOOM_HOOKS_DIR", value),
            None => std::env::remove_var("LOOM_HOOKS_DIR"),
        }
    }
}

fn manual_orchestrator(work_dir: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        manual_mode: true,
        ..Default::default()
    };
    Orchestrator::new(config, create_test_graph()).unwrap()
}

fn v2_stage(status: StageStatus, session: Option<&str>) -> Stage {
    Stage {
        id: "test-stage".to_string(),
        name: "Test Stage".to_string(),
        status,
        session: session.map(str::to_string),
        working_dir: Some(".".to_string()),
        plan_version: 2,
        stage_type: StageType::Standard,
        contracts: vec![contract()],
        ..Stage::default()
    }
}

/// A running contract session for `test-stage`, recorded on disk.
fn contract_session(work_dir: &Path) -> Session {
    let mut session = Session::new_contract("test-stage");
    session.status = SessionStatus::Running;
    save_session(&session, work_dir).unwrap();
    session
}

/// The worktree handle the executor keeps for a running stage.
fn track_worktree(orchestrator: &mut Orchestrator, repo_root: &Path) {
    let path = repo_root.join(".worktrees").join("test-stage");
    std::fs::create_dir_all(&path).unwrap();
    let worktree = Worktree::new(
        "test-stage".to_string(),
        path,
        "loom/test-stage".to_string(),
    );
    orchestrator
        .active_worktrees
        .insert("test-stage".to_string(), worktree);
}

fn assigned_session(work_dir: &Path, stage: &Stage) -> Session {
    let id = stage.session.as_deref().expect("the stage names its agent");
    load_session_exact(work_dir, id)
        .unwrap()
        .expect("the assigned session has a record")
}

fn assigned_writer(work: &Path, stage: &Stage) -> Session {
    let id = stage
        .unit_record
        .contract_session
        .as_deref()
        .expect("writer slot");
    load_session_exact(work, id)
        .unwrap()
        .expect("writer record")
}

fn track_beside(
    orchestrator: &mut Orchestrator,
    work: &Path,
    status: StageStatus,
    writer: &Session,
) -> Session {
    let mut implementer = Session::new();
    implementer.assign_to_stage("test-stage".to_string());
    implementer.status = SessionStatus::Running;
    save_session(&implementer, work).unwrap();
    let mut stage = v2_stage(status, Some(&implementer.id));
    stage.unit_record.contract_session = Some(writer.id.clone());
    create_stage(&stage, work).unwrap();
    orchestrator.graph.mark_executing("test-stage").unwrap();
    let root = orchestrator.config.repo_root.clone();
    track_worktree(orchestrator, &root);
    orchestrator
        .active_sessions
        .insert(stage.id.clone(), implementer.clone());
    orchestrator
        .contract_sessions
        .insert(stage.id, writer.clone());
    implementer
}

fn assert_stage_session_unchanged(
    orchestrator: &Orchestrator,
    stage: &Stage,
    implementer: &Session,
) {
    assert_eq!(stage.session.as_ref(), Some(&implementer.id));
    assert_eq!(
        orchestrator.active_sessions["test-stage"].id,
        implementer.id
    );
}

fn stage_jobs(work: &Path, implementer: &Session) -> (JobRecord, JobRecord) {
    let request = SubmitRequest {
        stage_id: "test-stage",
        session_id: &implementer.id,
        request_id: "check-request",
        kind: JobKind::Check,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    let Submission::Queued(check) = submit(work, &request, chrono::Utc::now()).unwrap() else {
        panic!("expected a queued check");
    };
    let test = JobRecord {
        id: new_job_id(),
        kind: JobKind::Test,
        state: JobState::Running,
        head: String::new(),
        tree_digest: String::new(),
        requests: Vec::new(),
        ..check.clone()
    };
    test_jobs::save_record(work, &test).unwrap();
    (check, test)
}

fn assert_jobs_unchanged(work: &Path, check: &JobRecord, test: &JobRecord) {
    let current = load_current(work, "test-stage").unwrap().unwrap();
    assert_eq!(current.id, check.id);
    assert_eq!(current.state, JobState::Queued);
    let running = test_jobs::load_record(work, "test-stage", &test.id)
        .unwrap()
        .unwrap();
    assert_eq!(running.state, JobState::Running);
}

fn session_count(work: &Path) -> usize {
    enumerate_sessions(work).unwrap().records.len()
}

#[test]
#[serial]
fn stage_session_starts_with_writer() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    contract_worktree(temp.path(), "test-stage");
    create_stage(&v2_stage(StageStatus::Queued, None), &work).unwrap();
    let mut orchestrator = manual_orchestrator(&work, temp.path());

    orchestrator.start_stage("test-stage").unwrap();

    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    let implementer = assigned_session(&work, &stage);
    let writer = assigned_writer(&work, &stage);
    assert_eq!(implementer.session_type, SessionType::Stage);
    assert_eq!(writer.session_type, SessionType::Contract);
    for id in [&implementer.id, &writer.id] {
        assert!(work.join("signals").join(format!("{id}.md")).is_file());
    }
    assert_eq!(
        orchestrator.active_sessions["test-stage"].id,
        implementer.id
    );
    assert_eq!(orchestrator.contract_sessions["test-stage"].id, writer.id);
}

#[test]
#[serial]
fn contract_phase_finished_retires_writer_only() {
    require_orphan_signals!();
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let writer = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    let implementer = track_beside(&mut orchestrator, &work, StageStatus::Executing, &writer);
    let implementer_process = orphan();
    write_test_pid_identity(&work, &implementer, implementer_process.pid()).unwrap();
    let (check, test) = stage_jobs(&work, &implementer);
    write_test_freeze(&work, "test-stage", &writer.id);
    let before = session_count(&work);

    // The PID file keeps the first attempt on the automatic kill path.
    write_pid_file(&work, &writer, None);
    orchestrator
        .on_contract_phase_finished("test-stage", &writer.id)
        .unwrap();
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);

    let writer_process = orphan();
    write_test_pid_identity(&work, &writer, writer_process.pid()).unwrap();
    orchestrator
        .on_contract_phase_finished("test-stage", &writer.id)
        .unwrap();

    assert!(!crate::process::is_process_alive(writer_process.pid()));
    assert!(crate::process::is_process_alive(implementer_process.pid()));
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
    assert!(!orchestrator.contract_sessions.contains_key("test-stage"));
    assert_eq!(session_count(&work), before);
    assert_jobs_unchanged(&work, &check, &test);
}

#[test]
#[serial]
fn manual_release_of_an_unlaunched_writer_keeps_the_stage_session() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let writer = contract_session(&work);
    let writer_signal = work.join("signals").join(format!("{}.md", writer.id));
    std::fs::create_dir_all(writer_signal.parent().unwrap()).unwrap();
    std::fs::write(&writer_signal, "# Contract Signal\n").unwrap();
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    let implementer = track_beside(&mut orchestrator, &work, StageStatus::Executing, &writer);
    write_test_freeze(&work, "test-stage", &writer.id);
    let before = session_count(&work);

    orchestrator
        .on_contract_phase_finished("test-stage", &writer.id)
        .unwrap();

    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
    assert_eq!(session_count(&work), before);
    let released = load_session_exact(&work, &writer.id).unwrap().unwrap();
    assert!(
        released.status.is_terminal(),
        "a writer left in progress would read as a survivor to every later takedown"
    );
    assert!(!writer_signal.exists());
}

#[test]
#[serial]
fn manual_tick_retires_a_frozen_writer() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    contract_worktree(temp.path(), "test-stage");
    create_stage(&v2_stage(StageStatus::Queued, None), &work).unwrap();
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    orchestrator.start_stage("test-stage").unwrap();
    let started = load_stage("test-stage", &work).unwrap();
    let implementer = assigned_session(&work, &started);
    let writer = assigned_writer(&work, &started);

    orchestrator.retire_frozen_writers();
    let unfrozen = load_stage("test-stage", &work).unwrap();
    assert_eq!(
        serde_json::to_value(&unfrozen).unwrap(),
        serde_json::to_value(&started).unwrap()
    );
    assert_eq!(orchestrator.contract_sessions["test-stage"].id, writer.id);
    assert_stage_session_unchanged(&orchestrator, &unfrozen, &implementer);

    write_test_freeze(&work, "test-stage", &writer.id);
    orchestrator.retire_frozen_writers();

    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
    let released = load_session_exact(&work, &writer.id).unwrap().unwrap();
    assert!(released.status.is_terminal());

    orchestrator.retire_frozen_writers();
    let after = load_stage("test-stage", &work).unwrap();
    assert_eq!(
        serde_json::to_value(after).unwrap(),
        serde_json::to_value(stage).unwrap()
    );
}

#[test]
#[serial]
fn auto_mode_leaves_the_retirement_to_the_monitor() {
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let writer = contract_session(&work);
    let mut orchestrator = orchestrator_for(&work, temp.path());
    let implementer = track_beside(&mut orchestrator, &work, StageStatus::Executing, &writer);
    write_test_freeze(&work, "test-stage", &writer.id);

    orchestrator.retire_frozen_writers();

    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_eq!(orchestrator.contract_sessions["test-stage"].id, writer.id);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
}

/// The legacy writer handoff requeues the stage. Its next start fills both
/// slots while the contracts are still unfrozen.
#[test]
#[serial]
fn contract_writer_ceiling_handoff_continues_as_contract_writer() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    contract_worktree(temp.path(), "test-stage");
    let writer = contract_session(&work);
    create_stage(
        &v2_stage(StageStatus::NeedsHandoff, Some(&writer.id)),
        &work,
    )
    .unwrap();
    // A start time no process could have: the takedown probes the writer dead.
    write_pid_file(&work, &writer, Some(u64::MAX));
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    orchestrator.graph.mark_executing("test-stage").unwrap();

    orchestrator
        .on_needs_handoff(&writer.id, "test-stage")
        .unwrap();
    let requeued = load_stage("test-stage", &work).unwrap();
    assert_eq!(requeued.status, StageStatus::Queued);
    orchestrator.start_stage("test-stage").unwrap();

    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(
        assigned_session(&work, &stage).session_type,
        SessionType::Stage
    );
    let successor = assigned_writer(&work, &stage);
    assert_ne!(successor.id, writer.id);
    assert_eq!(successor.session_type, SessionType::Contract);
    let signal_path = work.join("signals").join(format!("{}.md", successor.id));
    let signal = std::fs::read_to_string(signal_path).unwrap();
    assert!(signal.contains("# Contract Signal:"), "{signal}");
}

fn end_writer(work: &Path, writer: &Session) {
    let mut ended = writer.clone();
    ended.status = SessionStatus::Crashed;
    save_session(&ended, work).unwrap();
}

#[test]
#[serial]
fn contract_session_exit_without_freeze_respawns() {
    require_orphan_signals!();
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let mut writer = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    let implementer = track_beside(&mut orchestrator, &work, StageStatus::Executing, &writer);
    let process = orphan();
    write_test_pid_identity(&work, &implementer, process.pid()).unwrap();

    for spent in 1..=3 {
        end_writer(&work, &writer);
        orchestrator
            .on_contract_session_ended("test-stage", &writer.id)
            .unwrap();
        let stage = load_stage("test-stage", &work).unwrap();
        assert_eq!(stage.status, StageStatus::Executing);
        assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
        assert!(crate::process::is_process_alive(process.pid()));
        let replacement = assigned_writer(&work, &stage);
        assert_ne!(replacement.id, writer.id);
        assert_eq!(replacement.session_type, SessionType::Contract);
        assert_eq!(attempts_spent(&work, "test-stage").unwrap(), spent);
        writer = replacement;
    }

    end_writer(&work, &writer);
    orchestrator
        .on_contract_session_ended("test-stage", &writer.id)
        .unwrap();
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(
        stage.review_reason.as_deref(),
        Some("contract session ended 3 times without freezing contracts")
    );
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
    assert!(!orchestrator.active_sessions.contains_key("test-stage"));
    assert!(!orchestrator.contract_sessions.contains_key("test-stage"));
    assert!(!crate::process::is_process_alive(process.pid()));
    assert_eq!(attempts_spent(&work, "test-stage").unwrap(), 3);
}

#[test]
#[serial]
fn a_held_admission_lock_defers_a_replacement_without_charging_it() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let ended = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    let implementer = track_beside(&mut orchestrator, &work, StageStatus::Executing, &ended);
    end_writer(&work, &ended);

    let holder = crate::fs::stage_admission::lock(&work, "test-stage").unwrap();
    let error = orchestrator
        .on_contract_session_ended("test-stage", &ended.id)
        .unwrap_err();
    assert!(format!("{error:#}").contains("held the lock"), "{error:#}");
    assert_eq!(attempts_spent(&work, "test-stage").unwrap(), 0);
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.unit_record.contract_session.as_ref(), Some(&ended.id));
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);

    drop(holder);
    orchestrator
        .on_contract_session_ended("test-stage", &ended.id)
        .unwrap();
    assert_eq!(attempts_spent(&work, "test-stage").unwrap(), 1);
    let stage = load_stage("test-stage", &work).unwrap();
    assert_ne!(assigned_writer(&work, &stage).id, ended.id);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
}

/// A charge that fails leaves the ended writer tracked: forgetting it would let
/// the next tick launch a replacement nothing paid for.
#[test]
#[serial]
fn a_failed_charge_keeps_the_ended_writer_tracked() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let ended = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    track_beside(&mut orchestrator, &work, StageStatus::Executing, &ended);
    end_writer(&work, &ended);
    let attempts = work.join("contracts").join("test-stage").join("attempts");
    std::fs::create_dir_all(attempts.parent().unwrap()).unwrap();
    std::fs::write(&attempts, "junk").unwrap();
    let records = session_count(&work);

    orchestrator
        .on_contract_session_ended("test-stage", &ended.id)
        .unwrap_err();
    orchestrator.respawn_missing_writers();

    assert_eq!(session_count(&work), records);
}

/// The ended writer's exit and the replacement that failed before the stage
/// named it cost one attempt each, and the old writer raises no second exit.
#[test]
#[serial]
fn a_replacement_that_fails_before_it_is_named_charges_the_exit_once() {
    use std::os::unix::fs::PermissionsExt;
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let ended = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    let implementer = track_beside(&mut orchestrator, &work, StageStatus::Executing, &ended);
    end_writer(&work, &ended);
    let sessions = work.join("sessions");
    let set_mode =
        |mode| std::fs::set_permissions(&sessions, std::fs::Permissions::from_mode(mode)).unwrap();

    // No record can be written for the replacement.
    set_mode(0o555);
    orchestrator
        .on_contract_session_ended("test-stage", &ended.id)
        .unwrap();
    set_mode(0o755);

    assert_eq!(attempts_spent(&work, "test-stage").unwrap(), 2);
    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.unit_record.contract_session, None);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);

    orchestrator
        .on_contract_session_ended("test-stage", &ended.id)
        .unwrap();

    assert_eq!(attempts_spent(&work, "test-stage").unwrap(), 2);
}

#[path = "contract_phase_wait_tests.rs"]
mod wait_tests;

#[path = "contract_phase_heartbeat_tests.rs"]
mod heartbeat_tests;
