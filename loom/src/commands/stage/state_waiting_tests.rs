//! The question hooks track the stage session's and the writer's waits.

use std::path::PathBuf;

use tempfile::TempDir;

use super::{apply_reset, mark_waiting, resume_wait};
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{create_stage, load_stage};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::StageStatus;
use crate::verify::contracts::refusal::{
    record_daemon_refusal, take_daemon_refusal, writer_wait, RefusalSource,
};
use crate::verify::contracts::test_support::{contract_stage, write_test_freeze};

const STAGE: &str = "s1";

fn contract_writer_stage() -> (TempDir, PathBuf, String, String) {
    let tmp = TempDir::new().unwrap();
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut writer = Session::new_contract(STAGE);
    writer.status = SessionStatus::Running;
    save_session(&writer, &work).unwrap();
    let mut implementer = Session::new();
    implementer.assign_to_stage(STAGE.to_string());
    implementer.status = SessionStatus::Running;
    save_session(&implementer, &work).unwrap();
    let mut stage = contract_stage(STAGE, &implementer.id);
    stage.unit_record.contract_session = Some(writer.id.clone());
    create_stage(&stage, &work).unwrap();
    (tmp, work, writer.id, implementer.id)
}

#[test]
fn a_writers_question_leaves_the_stage_executing() {
    let (_tmp, work, writer, _) = contract_writer_stage();

    mark_waiting(&work, STAGE, Some(&writer)).unwrap();
    let stage = load_stage(STAGE, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert!(writer_wait::waits(&work, STAGE, &writer));
    assert!(!writer_wait::waits(&work, STAGE, "replacement-writer"));

    resume_wait(&work, STAGE, Some(&writer)).unwrap();
    assert!(!writer_wait::waits(&work, STAGE, &writer));
}

#[test]
fn a_writers_answer_does_not_end_the_stage_sessions_wait() {
    let (_tmp, work, writer, implementer) = contract_writer_stage();
    mark_waiting(&work, STAGE, Some(&writer)).unwrap();
    mark_waiting(&work, STAGE, Some(&implementer)).unwrap();
    assert_eq!(
        load_stage(STAGE, &work).unwrap().status,
        StageStatus::WaitingForInput
    );

    resume_wait(&work, STAGE, Some(&writer)).unwrap();
    assert_eq!(
        load_stage(STAGE, &work).unwrap().status,
        StageStatus::WaitingForInput
    );
    assert!(!writer_wait::waits(&work, STAGE, &writer));

    resume_wait(&work, STAGE, Some(&implementer)).unwrap();
    assert_eq!(
        load_stage(STAGE, &work).unwrap().status,
        StageStatus::Executing
    );
}

#[test]
fn a_reset_clears_the_contract_writer() {
    let (_tmp, work, _, _) = contract_writer_stage();
    let mut stage = load_stage(STAGE, &work).unwrap();
    apply_reset(&mut stage, 0);
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
}

#[test]
fn a_refused_or_frozen_writer_leaves_the_stage_executing() {
    let (_tmp, work, writer, _) = contract_writer_stage();
    let problems = vec!["src/lib.rs is not a contract file".to_string()];
    record_daemon_refusal(&work, STAGE, &writer, &problems, RefusalSource::Daemon).unwrap();
    let before = load_stage(STAGE, &work).unwrap();
    assert_eq!(before.status, StageStatus::Executing);
    let before = serde_json::to_value(before).unwrap();

    for frozen in [false, true] {
        if frozen {
            take_daemon_refusal(&work, STAGE).unwrap();
            write_test_freeze(&work, STAGE, &writer);
        }
        mark_waiting(&work, STAGE, Some(&writer)).unwrap();
        let stage = load_stage(STAGE, &work).unwrap();
        assert_eq!(serde_json::to_value(stage).unwrap(), before);
        assert!(writer_wait::waits(&work, STAGE, &writer));
        resume_wait(&work, STAGE, Some(&writer)).unwrap();
    }
}

/// A retired writer may still be running: neither its question nor its answer
/// is the stage session's.
#[test]
fn a_retired_writer_never_touches_the_stage_record() {
    let (_tmp, work, writer, implementer) = contract_writer_stage();
    crate::fs::stage_store::update_stage(STAGE, &work, |stage| {
        stage.unit_record.contract_session = None;
        Ok(())
    })
    .unwrap();

    mark_waiting(&work, STAGE, Some(&writer)).unwrap();
    assert_eq!(
        load_stage(STAGE, &work).unwrap().status,
        StageStatus::Executing
    );

    mark_waiting(&work, STAGE, Some(&implementer)).unwrap();
    resume_wait(&work, STAGE, Some(&writer)).unwrap();
    assert_eq!(
        load_stage(STAGE, &work).unwrap().status,
        StageStatus::WaitingForInput
    );
}
