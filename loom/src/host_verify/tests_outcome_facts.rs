//! The run facts an acceptance outcome records: `duration_ms` and `origin`
//! are optional on the wire, absent when unset, and `origin` takes only the
//! three `RunOrigin` names.

use super::{CriterionOutcome, RunOrigin};

#[test]
fn outcome_without_run_facts_parses_with_both_absent() {
    let json = r#"{"label":"acceptance-0","passed":true,"summary":"ok"}"#;
    let outcome: CriterionOutcome = serde_json::from_str(json).unwrap();
    assert_eq!(outcome.duration_ms, None);
    assert_eq!(outcome.origin, None);
}

#[test]
fn outcome_without_run_facts_serializes_without_their_keys() {
    let outcome = CriterionOutcome {
        label: "format".to_string(),
        passed: true,
        summary: "ok".to_string(),
        log: None,
        duration_ms: None,
        origin: None,
    };
    let value = serde_json::to_value(&outcome).unwrap();
    let object = value.as_object().unwrap();
    assert!(!object.contains_key("duration_ms"));
    assert!(!object.contains_key("origin"));
}

#[test]
fn run_origin_kept_is_lowercase_and_unknown_origin_fails_to_parse() {
    assert_eq!(
        serde_json::to_string(&RunOrigin::Kept).unwrap(),
        r#""kept""#
    );
    let unknown = r#"{"label":"acceptance-0","passed":true,"summary":"ok","origin":"other"}"#;
    assert!(serde_json::from_str::<CriterionOutcome>(unknown).is_err());
}
