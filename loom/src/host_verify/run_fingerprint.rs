//! Fingerprints for failed verification runs.

use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};

use super::CriterionOutcome;
use crate::verify::contracts::completion::{is_contract_label, without_output};

static DURATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b\d+(?:\.\d+)?\s?(?:ns|µs|us|ms|s|secs?|seconds|m|mins?|minutes|h)\b")
        .expect("valid duration regex")
});

/// The part of a failed outcome's summary the fingerprint hashes. A contract outcome
/// stops before the quoted output of its run (`OUTPUT_LABEL`), which carries per-run
/// values such as thread ids, temp paths and ports; any other outcome is hashed whole,
/// as it may quote the label in its own text.
fn hashed_part(outcome: &CriterionOutcome) -> &str {
    if is_contract_label(&outcome.label) {
        without_output(&outcome.summary)
    } else {
        &outcome.summary
    }
}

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
        hasher.update(DURATION.replace_all(hashed_part(outcome), "<t>").as_bytes());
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

#[cfg(test)]
mod contract_tests;
