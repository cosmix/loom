//! The writer's heartbeat file goes with the writer it belongs to.

use super::*;
use crate::orchestrator::monitor::heartbeat::{contract_heartbeat_path, Heartbeat};

fn write_writer_heartbeat(work: &Path, session_id: &str) {
    let path = contract_heartbeat_path(work, "test-stage");
    let heartbeat = Heartbeat::new("test-stage".to_string(), session_id.to_string());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, serde_json::to_string(&heartbeat).unwrap()).unwrap();
}

/// End a writer whose heartbeat file belongs to `owner`, or to the writer
/// itself, and return whether the file is left.
fn heartbeat_left_after_writer_ended(owner: Option<&str>) -> bool {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let writer = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    track_beside(&mut orchestrator, &work, StageStatus::Executing, &writer);
    end_writer(&work, &writer);
    write_writer_heartbeat(&work, owner.unwrap_or(&writer.id));

    orchestrator
        .on_contract_session_ended("test-stage", &writer.id)
        .unwrap();

    contract_heartbeat_path(&work, "test-stage").exists()
}

#[test]
#[serial]
fn an_ended_writer_takes_its_heartbeat_with_it() {
    assert!(!heartbeat_left_after_writer_ended(None));
}

#[test]
#[serial]
fn an_ended_writer_leaves_another_sessions_heartbeat() {
    assert!(heartbeat_left_after_writer_ended(Some("another-writer")));
}
