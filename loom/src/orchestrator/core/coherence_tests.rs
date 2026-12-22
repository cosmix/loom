//! Unit tests for [`super::Orchestrator::reconcile_executing_stages`], the
//! per-tick watchdog for an `Executing` stage that no longer names a live
//! worker session of its own kind.
//!
//! Fixtures mirror `stage_executor_tests.rs`: they are private to that
//! module, so the same small set is duplicated here.

use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{load_stage, save_stage};
use crate::models::failure::FailureType;
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::Stage;
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::ExecutionGraph;
use crate::verify::contracts::test_support::contract;
use tempfile::TempDir;

/// A scratch `.loom/work` directory.
fn work_dir() -> TempDir {
    let temp = TempDir::new().unwrap();
    let work = temp.path().join(".loom/work");
    std::fs::create_dir_all(&work).unwrap();
    temp
}

fn orchestrator_for(work_dir: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

fn stage_at(work_dir: &Path, stage_id: &str, status: StageStatus) {
    let mut stage = Stage::new(stage_id.to_string(), None);
    stage.id = stage_id.to_string();
    stage.status = status;
    save_stage(&stage, work_dir).unwrap();
}

fn session_for(stage_id: &str, status: SessionStatus) -> Session {
    let mut session = Session::new();
    session.assign_to_stage(stage_id.to_string());
    session.status = status;
    session
}

/// The PID file the wrapper script writes at spawn, naming this test process
/// so the identity probe answers `VerifiedAlive`.
fn spawn_a_live_agent(work_dir: &Path, session: &Session) {
    write_test_pid_identity(work_dir, session, std::process::id()).unwrap();
}

#[test]
fn an_executing_stage_pointing_at_an_adjudicator_is_relinked_to_its_live_worker() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");

    let mut adjudication = Session::new_adjudication("alpha");
    adjudication.status = SessionStatus::Running;
    spawn_a_live_agent(&work, &adjudication);
    save_session(&adjudication, &work).unwrap();

    let stage_session = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &stage_session);
    save_session(&stage_session, &work).unwrap();

    stage_at(&work, "alpha", StageStatus::Executing);
    crate::fs::stage_store::update_stage("alpha", &work, |s| {
        s.session = Some(adjudication.id.clone());
        Ok(())
    })
    .unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Executing);
    assert_eq!(after.session.as_deref(), Some(stage_session.id.as_str()));
    assert_eq!(
        orchestrator
            .active_sessions
            .get("alpha")
            .map(|s| s.id.as_str()),
        Some(stage_session.id.as_str())
    );
}

#[test]
fn an_executing_stage_with_no_live_worker_is_blocked() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");

    let mut adjudication = Session::new_adjudication("alpha");
    adjudication.status = SessionStatus::Running;
    spawn_a_live_agent(&work, &adjudication);
    save_session(&adjudication, &work).unwrap();

    stage_at(&work, "alpha", StageStatus::Executing);
    crate::fs::stage_store::update_stage("alpha", &work, |s| {
        s.session = Some(adjudication.id.clone());
        Ok(())
    })
    .unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Blocked);
    assert_eq!(
        after.failure_info.map(|f| f.failure_type),
        Some(FailureType::InfrastructureError)
    );
    assert!(after.session.is_none());
}

#[test]
fn uncertain_worker_inventory_keeps_the_executing_assignment() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    let mut adjudication = Session::new_adjudication("alpha");
    adjudication.status = SessionStatus::Running;
    spawn_a_live_agent(&work, &adjudication);
    save_session(&adjudication, &work).unwrap();
    std::fs::write(work.join("sessions").join("broken.md"), "malformed").unwrap();
    stage_at(&work, "alpha", StageStatus::Executing);
    crate::fs::stage_store::update_stage("alpha", &work, |stage| {
        stage.session = Some(adjudication.id.clone());
        Ok(())
    })
    .unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Executing);
    assert_eq!(after.session.as_deref(), Some(adjudication.id.as_str()));
}

#[test]
fn a_coherent_executing_stage_is_left_alone() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");

    let stage_session = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &stage_session);
    save_session(&stage_session, &work).unwrap();

    stage_at(&work, "alpha", StageStatus::Executing);
    crate::fs::stage_store::update_stage("alpha", &work, |s| {
        s.session = Some(stage_session.id.clone());
        Ok(())
    })
    .unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Executing);
    assert_eq!(after.session.as_deref(), Some(stage_session.id.as_str()));
}

/// An executing v2 stage whose `session` names its live contract writer.
fn stage_naming_its_writer(work: &Path) -> Session {
    let mut writer = Session::new_contract("alpha");
    writer.status = SessionStatus::Running;
    spawn_a_live_agent(work, &writer);
    save_session(&writer, work).unwrap();

    stage_at(work, "alpha", StageStatus::Executing);
    crate::fs::stage_store::update_stage("alpha", work, |s| {
        s.session = Some(writer.id.clone());
        s.plan_version = 2;
        s.contracts = vec![contract()];
        Ok(())
    })
    .unwrap();
    writer
}

/// The writer is never the stage's session: the stage is re-linked to a live
/// stage session, or blocked when there is none, and the writer runs on.
#[test]
fn an_executing_stage_naming_its_writer_as_its_session_is_repaired_to_the_stage_session() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    let writer = stage_naming_its_writer(&work);
    let mut worker = session_for("alpha", SessionStatus::Running);
    worker.created_at -= chrono::Duration::minutes(5);
    spawn_a_live_agent(&work, &worker);
    save_session(&worker, &work).unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Executing);
    assert_eq!(after.session.as_ref(), Some(&worker.id));
    assert_eq!(orchestrator.active_sessions["alpha"].id, worker.id);
    assert_eq!(
        after.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_eq!(orchestrator.contract_sessions["alpha"].id, writer.id);
}

#[test]
fn an_executing_stage_naming_its_writer_with_no_stage_session_is_blocked() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    let writer = stage_naming_its_writer(&work);

    let mut orchestrator = orchestrator_for(&work, temp.path());
    track_contract_session(&mut orchestrator, "alpha", writer.clone());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Blocked);
    assert_eq!(after.session, None);
    let evidence = after.failure_info.unwrap().evidence.join("\n");
    assert!(
        evidence.contains("not the stage's worker kind"),
        "{evidence}"
    );
    assert!(!orchestrator.active_sessions.contains_key("alpha"));
    assert_eq!(orchestrator.contract_sessions["alpha"].id, writer.id);
    let live = live_contract_writers(&work, &load_stage("alpha", &work).unwrap()).unwrap();
    assert_eq!(live.len(), 1, "the writer still runs");
}

/// A repair does not replace a tracked writer that still runs.
#[test]
fn a_repair_keeps_a_different_tracked_writer() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    stage_naming_its_writer(&work);
    let worker = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &worker);
    save_session(&worker, &work).unwrap();
    let held = Session::new_contract("alpha");
    spawn_a_live_agent(&work, &held);

    let mut orchestrator = orchestrator_for(&work, temp.path());
    track_contract_session(&mut orchestrator, "alpha", held.clone());
    orchestrator.reconcile_executing_stages();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.session, Some(worker.id));
    assert_eq!(after.unit_record.contract_session, None);
    assert_eq!(orchestrator.contract_sessions["alpha"].id, held.id);
}
