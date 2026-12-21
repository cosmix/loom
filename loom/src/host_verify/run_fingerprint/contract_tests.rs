//! Contract: the output block a failed contract's summary carries does not
//! enter the failure fingerprint.

use super::failing_fingerprint;
use crate::host_verify::CriterionOutcome;
use crate::verify::contracts::completion::OUTPUT_LABEL;

/// A failed `contract:a` outcome whose summary names `contract` in its failure
/// line and quotes `panic_line` in its labelled output block.
fn failed(contract: &str, panic_line: &str) -> CriterionOutcome {
    let summary = format!(
        "contract '{contract}' fails: cargo test --lib a::contract_test\n\
         {OUTPUT_LABEL}\n```text\n---- stdout ----\n{panic_line}\n```"
    );
    CriterionOutcome {
        label: "contract:a".into(),
        passed: false,
        summary,
        log: None,
        duration_ms: None,
        origin: None,
    }
}

#[test]
fn contract_output_does_not_change_the_failure_fingerprint() {
    let first = failed(
        "a",
        "thread x (3701442) panicked at target/.tmpAbC123/a.rs:1",
    );
    let second = failed(
        "a",
        "thread x (2210987) panicked at target/.tmpZyX987/a.rs:1",
    );
    let other = failed(
        "b",
        "thread x (3701442) panicked at target/.tmpAbC123/a.rs:1",
    );

    let first_print = failing_fingerprint(&[first], None).expect("a failed run has a fingerprint");
    let second_print = failing_fingerprint(&[second], None).expect("a fingerprint");
    let other_print = failing_fingerprint(&[other], None).expect("a fingerprint");

    assert_eq!(
        first_print, second_print,
        "the same failure printing another thread id or temporary path is the same failure"
    );
    assert_ne!(
        first_print, other_print,
        "a failure line naming another contract is a different failure"
    );
}
