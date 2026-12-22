//! A contract writer that dies while its stage waits for input is replaced.

use serial_test::serial;

use super::{
    assert_stage_session_unchanged, assigned_writer, contract_session, end_writer,
    handoff_work_dir, manual_orchestrator, track_beside, HooksDirGuard,
};
use crate::fs::stage_store::load_stage;
use crate::models::session::SessionType;
use crate::models::stage::StageStatus;

#[test]
#[serial]
fn a_dead_contract_writer_of_a_waiting_stage_is_replaced() {
    let _hooks = HooksDirGuard::install();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let first = contract_session(&work);
    let mut orchestrator = manual_orchestrator(&work, temp.path());
    let implementer = track_beside(
        &mut orchestrator,
        &work,
        StageStatus::WaitingForInput,
        &first,
    );
    end_writer(&work, &first);

    orchestrator
        .on_contract_session_ended("test-stage", &first.id)
        .unwrap();

    let stage = load_stage("test-stage", &work).unwrap();
    assert_eq!(stage.status, StageStatus::WaitingForInput);
    assert_stage_session_unchanged(&orchestrator, &stage, &implementer);
    let replacement = assigned_writer(&work, &stage);
    assert_ne!(replacement.id, first.id);
    assert_eq!(replacement.session_type, SessionType::Contract);
}
