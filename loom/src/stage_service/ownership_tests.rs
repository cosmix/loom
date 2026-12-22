use super::{matches_any_attempt, matches_attempt, Stage};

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
