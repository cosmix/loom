use super::{failing_fingerprint, CriterionOutcome};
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
