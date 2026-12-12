//! Contract `reachable-delete-needs-a-test-citation`: an accepted verdict may
//! delete a `reachable` entry only when it cites a test that executes the path;
//! a replacement needs no such citation.

use serde_json::{json, Value};

use crate::models::dispute::{CriterionField, DisputeKind, DisputeVerdict};
use crate::orchestrator::adjudication::verdict::{parse_and_validate_for, ValidationOutcome};

/// An accept on reachable entry 1 carrying `patch` and citing `file`.
fn accept(patch: Value, file: &str) -> String {
    json!({
        "verdict": "accept",
        "reasoning": "the reachable entry cannot hold in the derived graph",
        "citations": [
            {"file": file, "line": 3, "excerpt": "run()", "claim": "the path is executed"}
        ],
        "plan_patch": {
            "field": "reachable",
            "patches": [patch],
            "reason": "the entry was wrong"
        },
    })
    .to_string()
}

fn outcome(patch: Value, file: &str) -> ValidationOutcome {
    let kind = DisputeKind::criterion(CriterionField::Reachable, vec![1]);
    parse_and_validate_for(&accept(patch, file), &kind)
}

/// The `field` of an accepted verdict's plan patch, or the outcome when it is
/// not an accept.
fn accepted_field(outcome: ValidationOutcome) -> Result<String, ValidationOutcome> {
    match outcome {
        ValidationOutcome::Verdict(DisputeVerdict::Accept { plan_patch, .. }) => Ok(plan_patch
            .inner
            .get("field")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()),
        other => Err(other),
    }
}

#[test]
fn reachable_delete_needs_a_test_citation() {
    let delete = json!({"op": "delete", "index": 1});

    match outcome(delete.clone(), "src/lib.rs") {
        ValidationOutcome::Verdict(DisputeVerdict::NeedsMoreEvidence { questions }) => {
            assert!(
                questions.iter().any(|q| q.contains("test")),
                "the question asks for a test: {questions:?}"
            );
        }
        other => panic!("a delete citing only production code is not accepted: {other:?}"),
    }

    let field = accepted_field(outcome(delete, "tests/test_reach.py"));
    assert_eq!(field.as_deref().ok(), Some("reachable"), "{field:?}");

    let replace = json!({
        "op": "replace",
        "index": 1,
        "value": {"symbol": "run", "from": "main", "description": "d"}
    });
    let field = accepted_field(outcome(replace, "src/lib.rs"));
    assert_eq!(field.as_deref().ok(), Some("reachable"), "{field:?}");
}
