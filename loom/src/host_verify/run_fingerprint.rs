//! Fingerprints for failed verification runs.

use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};

use super::CriterionOutcome;

static DURATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b\d+(?:\.\d+)?\s?(?:ns|µs|us|ms|s|secs?|seconds|m|mins?|minutes|h)\b")
        .expect("valid duration regex")
});

/// Hashes failed criterion labels, normalized summaries, and any pipeline error.
pub fn failing_fingerprint(outcomes: &[CriterionOutcome], error: Option<&str>) -> Option<String> {
    let mut failures: Vec<_> = outcomes.iter().filter(|outcome| !outcome.passed).collect();
    if failures.is_empty() && error.is_none() {
        return None;
    }
    failures.sort_by(|left, right| left.label.cmp(&right.label));

    // Equality affects only failed check charges. Completions charge any fingerprint.
    // Revisit normalization if a runner prints another per-run value such as a
    // timestamp or temp path, which can delay a check loop's cap.
    let mut hasher = Sha256::new();
    for outcome in failures {
        hasher.update(outcome.label.as_bytes());
        hasher.update(b"\0");
        hasher.update(DURATION.replace_all(&outcome.summary, "<t>").as_bytes());
        hasher.update(b"\0");
    }
    if let Some(error) = error {
        hasher.update(DURATION.replace_all(error, "<t>").as_bytes());
    }
    Some(hex::encode(hasher.finalize()))
}

#[cfg(test)]
#[path = "run_fingerprint_tests.rs"]
mod tests;
