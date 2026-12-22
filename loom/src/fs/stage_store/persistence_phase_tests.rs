use tempfile::TempDir;

use super::{create_stage, load_stage, update_stage};
use crate::fs::session_files::save_session;
use crate::models::session::Session;
use crate::models::stage::{phases::Phase, Stage, StageStatus};

#[test]
fn retiring_the_writer_opens_the_executing_phase() {
    let temp = TempDir::new().unwrap();
    let work = temp.path();
    let stage = Stage::new("phased".to_owned(), None);
    let mut session = Session::new();
    session.stage_id = Some(stage.id.clone());
    let writer = Session::new_contract(&stage.id);
    create_stage(&stage, work).unwrap();
    save_session(&session, work).unwrap();
    save_session(&writer, work).unwrap();

    update_stage(&stage.id, work, |stage| {
        stage.status = StageStatus::Executing;
        stage.session = Some(session.id.clone());
        stage.unit_record.contract_session = Some(writer.id);
        Ok(())
    })
    .unwrap();
    let writing = load_stage(&stage.id, work).unwrap();
    let [contract] = writing.phases.as_slice() else {
        panic!("expected one contract span: {:?}", writing.phases);
    };
    assert_eq!(contract.phase, Phase::Contract);
    assert_eq!(contract.ended_at, None);

    update_stage(&stage.id, work, |stage| {
        stage.unit_record.contract_session = None;
        Ok(())
    })
    .unwrap();
    let implementing = load_stage(&stage.id, work).unwrap();
    let [contract, executing] = implementing.phases.as_slice() else {
        panic!(
            "expected contract and executing spans: {:?}",
            implementing.phases
        );
    };
    assert_eq!(contract.phase, Phase::Contract);
    assert_eq!(contract.ended_at, Some(executing.started_at));
    assert_eq!(executing.phase, Phase::Executing);
    assert_eq!(executing.ended_at, None);
}
