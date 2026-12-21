use super::{failing_fingerprint, CriterionOutcome};
use crate::verify::contracts::completion::OUTPUT_LABEL;
use sha2::{Digest, Sha256};

fn outcome(label: &str, passed: bool, summary: &str) -> CriterionOutcome {
    CriterionOutcome {
        label: label.into(),
        passed,
        summary: summary.into(),
        log: None,
        duration_ms: None,
        origin: None,
    }
}

#[test]
fn the_contract_output_block_is_not_hashed() {
    let first = outcome(
        "contract:a",
        false,
        &format!(
            "contract 'a' failed: exit 1\n{OUTPUT_LABEL}\n```text\nthread 123 /tmp/run1 :8080\n```"
        ),
    );
    let second = outcome(
        "contract:a",
        false,
        &format!(
            "contract 'a' failed: exit 1\n{OUTPUT_LABEL}\n```text\nthread 456 /tmp/run2 :9090\n```"
        ),
    );
    assert_eq!(
        failing_fingerprint(&[first], None),
        failing_fingerprint(&[second], None),
    );
}

#[test]
fn a_different_failure_line_changes_the_fingerprint() {
    let first = outcome(
        "contract:a",
        false,
        &format!("contract 'a' failed: exit 1\n{OUTPUT_LABEL}\n```text\nsame output\n```"),
    );
    let second = outcome(
        "contract:a",
        false,
        &format!("contract 'a' failed: exit 2\n{OUTPUT_LABEL}\n```text\nsame output\n```"),
    );
    assert_ne!(
        failing_fingerprint(&[first], None),
        failing_fingerprint(&[second], None),
    );
}

#[test]
fn an_acceptance_summary_quoting_the_label_keeps_its_tail_hashed() {
    let fingerprint = |failing: &str| {
        let summary = format!("expected `{OUTPUT_LABEL}` in the help text\nfailing: {failing}");
        failing_fingerprint(&[outcome("acceptance-0", false, &summary)], None)
    };
    assert_ne!(fingerprint("test_a"), fingerprint("test_b"));
}

#[test]
fn a_contract_summary_hashes_the_same_with_and_without_its_block() {
    let bare = outcome("contract:a", false, "contract 'a' fails: exit 1");
    let with_block = outcome(
        "contract:a",
        false,
        &format!("contract 'a' fails: exit 1\n{OUTPUT_LABEL}\n```text\nthread 1\n```"),
    );
    assert_eq!(
        failing_fingerprint(&[bare], None),
        failing_fingerprint(&[with_block], None)
    );
}

#[test]
fn a_completion_summary_hashes_without_its_blocks_or_their_headers() {
    let failure = "✗ contracts: contract check failed for stage 's1':\n  - contract 'a' fails";
    let with_block = outcome(
        "contracts",
        false,
        &format!("{failure}\ncontract 'a':\n{OUTPUT_LABEL}\n```text\nthread 1\n```\nguidance"),
    );
    assert_eq!(
        failing_fingerprint(&[outcome("contracts", false, failure)], None),
        failing_fingerprint(&[with_block], None)
    );
}

#[test]
fn normalizes_duration_without_hiding_the_failing_test() {
    let fingerprint = |summary| failing_fingerprint(&[outcome("tests", false, summary)], None);
    let first = fingerprint("test_a FAILED; finished in 0.52s");
    assert_eq!(first, fingerprint("test_a FAILED; finished in 3.90s"));
    assert_ne!(first, fingerprint("test_b FAILED; finished in 0.52s"));
}

#[test]
fn sorts_failures_and_ignores_passes() {
    let first = outcome("a", false, "first failure");
    let second = outcome("b", false, "second failure");
    let expected = failing_fingerprint(&[first.clone(), second.clone()], None);
    assert_eq!(
        expected,
        failing_fingerprint(&[second, outcome("a", true, "passed output"), first], None)
    );
}

#[test]
fn returns_none_for_success_and_hashes_an_error_alone() {
    assert_eq!(failing_fingerprint(&[outcome("a", true, "ok")], None), None);
    let expected = hex::encode(Sha256::digest("timed out after <t>"));
    assert_eq!(
        failing_fingerprint(&[], Some("timed out after 3.90s")).as_deref(),
        Some(expected.as_str())
    );
    assert!(failing_fingerprint(&[], Some("")).is_some());
}

#[test]
fn hashes_labels_and_normalized_summaries_with_nul_separators() {
    let expected = hex::encode(Sha256::digest(b"a\0error at <t>\0b\0failed\0after <t>"));
    assert_eq!(
        failing_fingerprint(
            &[
                outcome("b", false, "failed"),
                outcome("a", false, "error at 2 µs"),
            ],
            Some("after 3 minutes"),
        )
        .as_deref(),
        Some(expected.as_str())
    );
}

fn completion_error(output: Option<String>) -> String {
    use crate::verify::contracts::completion::{ContractCheck, ContractVerdict};
    ContractCheck {
        drift: vec![],
        contracts: vec![ContractVerdict {
            id: "a".into(),
            failures: vec!["contract 'a' fails: exit 1".into()],
            marker: Some("sandbox"),
            output,
        }],
    }
    .into_result("s1")
    .unwrap_err()
    .to_string()
}

#[test]
fn a_completion_fingerprint_ignores_whether_the_block_fit_or_was_dropped() {
    let fingerprint = |output: Option<String>, failure: &str| {
        let error = completion_error(output).replace("fails: exit 1", failure);
        let summary = format!("\u{2717} contracts: {error}");
        failing_fingerprint(&[outcome("contracts", false, &summary)], None)
    };
    let kept = fingerprint(Some("thread 1 :8080".into()), "fails: exit 1");
    let other_run = fingerprint(Some("thread 2 :9090".into()), "fails: exit 1");
    let dropped = fingerprint(Some("x".repeat(6_000)), "fails: exit 1");
    let none = fingerprint(None, "fails: exit 1");
    assert_eq!(kept, other_run);
    assert_eq!(kept, dropped);
    assert_eq!(kept, none);
    assert_ne!(
        kept,
        fingerprint(Some("thread 1 :8080".into()), "fails: exit 2")
    );
    assert_ne!(none, fingerprint(None, "fails: exit 2"));
}

#[test]
fn a_contract_fingerprint_ignores_whether_the_run_printed_output() {
    use crate::verify::contracts::completion::ContractVerdict;
    let fingerprint = |output: Option<&str>, failure: &str| {
        let verdict = ContractVerdict {
            id: "a".into(),
            failures: vec![format!("contract 'a' fails: {failure}")],
            marker: None,
            output: output.map(Into::into),
        };
        failing_fingerprint(
            &[outcome("contract:a", false, &verdict.failure_summary())],
            None,
        )
    };
    let kept = fingerprint(Some("thread 1 :8080"), "exit 1");
    assert_eq!(kept, fingerprint(Some("thread 2 :9090"), "exit 1"));
    assert_eq!(kept, fingerprint(None, "exit 1"));
    assert_ne!(kept, fingerprint(Some("thread 1 :8080"), "exit 2"));
}
