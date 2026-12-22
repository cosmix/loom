//! Crashes in either session slot are routed independently.

use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::save_stage;
use crate::models::session::SessionStatus;
use crate::orchestrator::core::OrchestratorConfig;
use crate::plan::ExecutionGraph;

fn running_pair() -> (tempfile::TempDir, Orchestrator, Session, Session) {
    let temp = tempfile::tempdir().unwrap();
    let work_dir = temp.path().join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let mut stage = Stage::new("test-stage".to_string(), None);
    let mut implementer = Session::new();
    implementer.assign_to_stage(stage.id.clone());
    implementer.status = SessionStatus::Running;
    let mut writer = Session::new_contract(&stage.id);
    writer.status = SessionStatus::Running;
    stage.plan_version = 2;
    stage.status = StageStatus::Executing;
    stage.session = Some(implementer.id.clone());
    stage.unit_record.contract_session = Some(writer.id.clone());
    save_stage(&stage, &work_dir).unwrap();
    save_session(&implementer, &work_dir).unwrap();
    save_session(&writer, &work_dir).unwrap();

    let config = OrchestratorConfig {
        work_dir,
        repo_root: temp.path().to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    let mut orchestrator =
        Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap();
    orchestrator
        .active_sessions
        .insert(stage.id.clone(), implementer.clone());
    orchestrator
        .contract_sessions
        .insert(stage.id, writer.clone());
    (temp, orchestrator, implementer, writer)
}

#[test]
fn crashed_writer_never_blocks_the_stage() {
    let (_temp, mut orchestrator, implementer, writer) = running_pair();
    let stage_id = implementer.stage_id.unwrap();
    let retry_count = orchestrator.load_stage(&stage_id).unwrap().retry_count;
    for _ in 0..2 {
        orchestrator
            .handle_session_crashed(&writer.id, Some(stage_id.clone()), None)
            .unwrap();

        let stage = orchestrator.load_stage(&stage_id).unwrap();
        assert_eq!(stage.status, StageStatus::Executing);
        assert_eq!(stage.retry_count, retry_count);
        assert_eq!(stage.session.as_ref(), Some(&implementer.id));
        assert_eq!(
            stage.unit_record.contract_session.as_ref(),
            Some(&writer.id)
        );
        assert_eq!(orchestrator.active_sessions[&stage_id].id, implementer.id);
        assert_eq!(orchestrator.contract_sessions[&stage_id].id, writer.id);
        assert!(orchestrator.reported_crashes.contains(&writer.id));
    }
}

#[test]
fn crashed_stage_session_keeps_writer() {
    let (_temp, mut orchestrator, implementer, writer) = running_pair();
    let stage_id = implementer.stage_id.unwrap();
    orchestrator
        .handle_session_crashed(&implementer.id, Some(stage_id.clone()), None)
        .unwrap();

    let stage = orchestrator.load_stage(&stage_id).unwrap();
    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(stage.retry_count, 1);
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_eq!(orchestrator.contract_sessions[&stage_id].id, writer.id);
    assert!(!orchestrator.active_sessions.contains_key(&stage_id));
}
