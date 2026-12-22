use super::{
    matches_any_attempt, matches_attempt, owns_stage_as, Session, SessionStatus, SessionType, Stage,
};

const EVERY_KIND: [SessionType; 5] = [
    SessionType::Stage,
    SessionType::Knowledge,
    SessionType::Merge,
    SessionType::Adjudication,
    SessionType::Contract,
];

fn stage_with_both_sessions() -> Stage {
    let mut stage = Stage::new("s".into(), None);
    stage.session = Some("impl-1".into());
    stage.unit_record.contract_session = Some("writer-1".into());
    stage
}

#[test]
fn a_contract_writer_session_matches() {
    assert!(matches_any_attempt(&stage_with_both_sessions(), "writer-1"));
}

#[test]
fn the_implementation_session_matches_both_ways() {
    let stage = stage_with_both_sessions();
    assert!(matches_any_attempt(&stage, "impl-1"));
    assert!(matches_attempt(&stage, "impl-1"));
    assert!(!matches_attempt(&stage, "writer-1"));
}

#[test]
fn another_stage_writer_does_not_match() {
    let stage = stage_with_both_sessions();
    assert!(!matches_any_attempt(&stage, "other-writer"));
    assert!(!matches_any_attempt(&stage, ""));

    let stage = Stage::new("s".into(), None);
    for session in ["impl-1", "writer-1", "other-writer", ""] {
        assert!(!matches_any_attempt(&stage, session));
    }
}

/// A running record of `kind` with `id`, working stage "s".
fn running(id: &str, kind: SessionType) -> Session {
    let mut session = Session::new();
    session.id = id.into();
    session.session_type = kind;
    session.stage_id = Some("s".into());
    session.status = SessionStatus::Running;
    session
}

fn owns(stage: &Stage, session: &Session, allowed: &[SessionType]) -> bool {
    owns_stage_as(stage, session, "s", &session.id, allowed)
}

#[test]
fn writer_owns_as_contract_only() {
    let stage = stage_with_both_sessions();
    let writer = running("writer-1", SessionType::Contract);
    assert!(owns(&stage, &writer, &[SessionType::Contract]));
    assert!(!owns(&stage, &writer, &[SessionType::Stage]));
}

#[test]
fn stage_session_never_owns_as_contract() {
    let stage = stage_with_both_sessions();
    let implementer = running("impl-1", SessionType::Stage);
    assert!(owns(&stage, &implementer, &[SessionType::Stage]));
    assert!(!owns(&stage, &implementer, &[SessionType::Contract]));

    for kind in EVERY_KIND {
        let through_companion = running("writer-1", kind);
        assert_eq!(
            owns(&stage, &through_companion, &EVERY_KIND),
            kind == SessionType::Contract,
            "a {kind} record named by contract_session"
        );
    }
}

#[test]
fn a_contract_record_on_either_pointer_owns_as_contract() {
    let stage = stage_with_both_sessions();
    for id in ["impl-1", "writer-1"] {
        let writer = running(id, SessionType::Contract);
        assert!(owns(&stage, &writer, &[SessionType::Contract]), "{id}");
    }
}

#[test]
fn retired_writer_owns_nothing() {
    let mut stage = stage_with_both_sessions();
    stage.unit_record.contract_session = None;
    let writer = running("writer-1", SessionType::Contract);
    assert!(!owns(&stage, &writer, &EVERY_KIND));
}

#[test]
fn other_stage_writer_refused() {
    let mut writer = running("writer-1", SessionType::Contract);
    writer.stage_id = Some("stage-b".into());
    assert!(!owns(&stage_with_both_sessions(), &writer, &EVERY_KIND));
}

#[test]
fn a_stopped_writer_owns_nothing() {
    let mut writer = running("writer-1", SessionType::Contract);
    writer.status = SessionStatus::Completed;
    assert!(!owns(&stage_with_both_sessions(), &writer, &EVERY_KIND));
}
