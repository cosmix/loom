//! Unit tests for [`super::Orchestrator::adopt_live_session_if_present`]'s
//! adoption per kind, the stage session and the contract writer each into its
//! slot, and for the on-disk status gate `start_stage` puts in front of it.
//!
//! Fixtures mirror `coherence_tests.rs`: they are private to that module, so
//! the same small set is duplicated here.

use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{load_stage, save_stage};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{Stage, StageType};
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::schema::StageDefinition;
use crate::plan::ExecutionGraph;
use crate::verify::contracts::test_support::{contract, write_test_freeze};
use std::path::Path;
use tempfile::TempDir;

/// A scratch `.loom/work` directory.
fn work_dir() -> TempDir {
    let temp = TempDir::new().unwrap();
    let work = temp.path().join(".loom/work");
    std::fs::create_dir_all(&work).unwrap();
    temp
}

/// An orchestrator whose graph holds `alpha` as `Queued`, whatever its file
/// says: what `start_stage` sees when the file moved on after the tick's
/// graph sync.
fn orchestrator_for(work_dir: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    let graph = ExecutionGraph::build(vec![StageDefinition {
        id: "alpha".to_string(),
        name: "alpha".to_string(),
        working_dir: ".".to_string(),
        ..Default::default()
    }])
    .unwrap();
    let mut orchestrator = Orchestrator::new(config, graph).unwrap();
    orchestrator
        .graph
        .force_status("alpha", StageStatus::Queued)
        .unwrap();
    orchestrator
}

fn queued_stage(work_dir: &Path, stage_type: StageType, plan_version: u32) {
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Queued;
    stage.stage_type = stage_type;
    stage.plan_version = plan_version;
    stage.contracts = vec![contract()];
    save_stage(&stage, work_dir).unwrap();
}

/// Stage `alpha` in `status`, naming `session` as its agent.
fn stage_in(work_dir: &Path, status: StageStatus, session: Option<&str>) {
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = status;
    stage.session = session.map(str::to_string);
    save_stage(&stage, work_dir).unwrap();
}

/// A live, recorded session for stage `alpha`: the PID file names this test
/// process so the identity probe answers `VerifiedAlive`.
fn live_session(work_dir: &Path, mut session: Session) -> Session {
    session.status = SessionStatus::Running;
    write_test_pid_identity(work_dir, &session, std::process::id()).unwrap();
    save_session(&session, work_dir).unwrap();
    session
}

fn stage_session() -> Session {
    let mut session = Session::new();
    session.assign_to_stage("alpha".to_string());
    session
}

/// The id `map` tracks for stage `alpha`.
fn tracked(map: &std::collections::HashMap<String, Session>) -> Option<&str> {
    map.get("alpha").map(|session| session.id.as_str())
}

/// A live contract writer goes to its own slot. It implements nothing, so the
/// stage stays `Queued` for the start that called to launch a stage session:
/// an `Executing` stage without one is blocked on the next pass.
#[test]
fn a_live_contract_session_is_adopted_for_a_v2_standard_stage() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    queued_stage(&work, StageType::Standard, 2);
    let contract = live_session(&work, Session::new_contract("alpha"));

    let mut orchestrator = orchestrator_for(&work, temp.path());
    assert_eq!(
        orchestrator.adopt_live_session_if_present("alpha").unwrap(),
        super::AdoptionResult::Absent
    );

    let after = load_stage("alpha", &work).unwrap();
    let writer = Some(contract.id.as_str());
    assert_eq!(after.status, StageStatus::Queued);
    assert_eq!(after.session, None);
    assert_eq!(after.unit_record.contract_session.as_deref(), writer);
    assert_eq!(tracked(&orchestrator.contract_sessions), writer);
    assert_eq!(tracked(&orchestrator.active_sessions), None);
}

/// A stage whose contracts are frozen needs no writer: a stray one is left
/// alone, in neither slot.
#[test]
fn a_live_contract_session_of_a_frozen_stage_is_left_alone() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    queued_stage(&work, StageType::Standard, 2);
    write_test_freeze(&work, "alpha", "session-writer");
    live_session(&work, Session::new_contract("alpha"));

    let mut orchestrator = orchestrator_for(&work, temp.path());
    assert_eq!(
        orchestrator.adopt_live_session_if_present("alpha").unwrap(),
        super::AdoptionResult::Absent
    );

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Queued);
    assert_eq!(after.unit_record.contract_session, None);
    assert_eq!(tracked(&orchestrator.contract_sessions), None);
}

/// The writer is newer than the worker, so an adoption of the newest session
/// of any kind would put it in the stage slot.
#[test]
fn both_live_sessions_are_adopted_per_kind() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    queued_stage(&work, StageType::Standard, 2);
    let mut worker = stage_session();
    worker.created_at -= chrono::Duration::minutes(5);
    let worker = live_session(&work, worker);
    let writer = live_session(&work, Session::new_contract("alpha"));

    let mut orchestrator = orchestrator_for(&work, temp.path());
    assert_eq!(
        orchestrator.adopt_live_session_if_present("alpha").unwrap(),
        super::AdoptionResult::Adopted
    );
    let after = load_stage("alpha", &work).unwrap();
    let (worker, writer) = (Some(worker.id.as_str()), Some(writer.id.as_str()));
    assert_eq!(after.status, StageStatus::Executing);
    assert_eq!(after.session.as_deref(), worker);
    assert_eq!(after.unit_record.contract_session.as_deref(), writer);
    assert_eq!(tracked(&orchestrator.active_sessions), worker);
    assert_eq!(tracked(&orchestrator.contract_sessions), writer);
}

/// v1 stages and non-standard stages have no contract phase: a contract
/// session is never adopted into their worker slot.
#[test]
fn a_contract_session_is_never_adopted_without_a_contract_phase() {
    for (stage_type, plan_version) in [(StageType::Standard, 1), (StageType::Knowledge, 2)] {
        let temp = work_dir();
        let work = temp.path().join(".loom/work");
        queued_stage(&work, stage_type, plan_version);
        live_session(&work, Session::new_contract("alpha"));

        let mut orchestrator = orchestrator_for(&work, temp.path());
        assert_eq!(
            orchestrator.adopt_live_session_if_present("alpha").unwrap(),
            super::AdoptionResult::Absent
        );
        let after = load_stage("alpha", &work).unwrap();
        assert_eq!(
            after.status,
            StageStatus::Queued,
            "v{plan_version} {stage_type:?}"
        );
    }
}

#[test]
fn malformed_only_session_inventory_prevents_replacement_spawn() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    queued_stage(&work, StageType::Standard, 1);
    let sessions = work.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("unreadable-worker.md"), "malformed").unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    assert!(matches!(
        orchestrator.start_stage("alpha").unwrap(),
        super::super::stage_executor::StartDisposition::Deferred
    ));

    let stage = load_stage("alpha", &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(stage.session.is_none());
    assert!(orchestrator.active_sessions.is_empty());
}

/// A stage the graph still holds `Queued` but whose file has moved on is not
/// the executor's to start: adopting its live agent would walk it back to
/// `Executing` out of a status it was put in on purpose, the way an escalated
/// dispute's idle worker was re-adopted. The graph node follows the file.
#[test]
fn start_stage_leaves_a_stage_whose_file_is_not_startable_alone() {
    for status in [
        StageStatus::NeedsHumanReview,
        StageStatus::NeedsAdjudication,
        StageStatus::WaitingForInput,
        StageStatus::CompletedWithFailures,
        StageStatus::MergeBlocked,
        StageStatus::Blocked,
        StageStatus::NeedsHandoff,
    ] {
        let temp = work_dir();
        let work = temp.path().join(".loom/work");
        let worker = live_session(&work, stage_session());
        stage_in(&work, status.clone(), Some(worker.id.as_str()));

        let mut orchestrator = orchestrator_for(&work, temp.path());
        orchestrator.start_stage("alpha").unwrap();

        let after = load_stage("alpha", &work).unwrap();
        assert_eq!(after.status, status, "the file's status must stand");
        assert_eq!(
            after.session.as_deref(),
            Some(worker.id.as_str()),
            "{status:?}"
        );
        assert!(orchestrator.active_sessions.is_empty(), "{status:?}");
        assert_eq!(
            orchestrator
                .graph
                .get_node("alpha")
                .map(|n| n.status.clone()),
            Some(status.clone()),
            "the graph node must follow the file"
        );
    }
}

/// Adoption walks only from `Queued`, so a `WaitingForDeps` stage with a live
/// worker is adopted once the dependency check has stepped it there, instead
/// of failing to adopt on every tick.
#[test]
fn start_stage_adopts_a_live_worker_once_a_waiting_stage_is_queued() {
    let temp = work_dir();
    let work = temp.path().join(".loom/work");
    let worker = live_session(&work, stage_session());
    stage_in(&work, StageStatus::WaitingForDeps, None);

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.start_stage("alpha").unwrap();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Executing);
    assert_eq!(after.session.as_deref(), Some(worker.id.as_str()));
    assert_eq!(
        orchestrator
            .active_sessions
            .get("alpha")
            .map(|s| s.id.as_str()),
        Some(worker.id.as_str())
    );
}
