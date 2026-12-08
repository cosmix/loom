//! Deduplication by location and distinctive claim words.

use std::collections::BTreeSet;
use std::path::Path;

use super::Finding;
use crate::planning::run_review::reference_location;

/// Words too common to tell two claims apart.
const STOP_WORDS: [&str; 34] = [
    "the", "and", "for", "with", "that", "this", "from", "but", "not", "are", "was", "its", "has",
    "have", "into", "only", "when", "which", "while", "would", "could", "should", "also", "then",
    "than", "does", "each", "one", "use", "uses", "still", "gives", "there", "they",
];
/// Two claims must share at least this many words.
const MIN_SHARED: usize = 5;
/// The share of the smaller claim's words the larger one must hold, as a fraction.
const SHARE: (usize, usize) = (3, 5);
/// How far apart two cited lines of one file may be: reviewers cite the line of a call, of its
/// function or of the condition, which a run review's reworded item moves by up to about twenty.
const NEAR_LINES: u64 = 30;

/// Whether two findings make similar claims about the same place.
pub fn same_finding(a: &Finding, b: &Finding) -> bool {
    a.where_
        .as_deref()
        .zip(b.where_.as_deref())
        .is_some_and(|(x, y)| same_place(x, y))
        && similar(&claim_words(a), &claim_words(b))
}

fn same_place(a: &str, b: &str) -> bool {
    match (reference_location(a), reference_location(b)) {
        (Some((x, i)), Some((y, j))) => {
            Path::new(x.trim_start_matches("./")) == Path::new(y.trim_start_matches("./"))
                && i.zip(j).is_none_or(|(i, j)| i.abs_diff(j) <= NEAR_LINES)
        }
        (None, None) => a == b,
        _ => false,
    }
}

/// A leading file reference, with optional line and trailing prose punctuation.
pub(super) fn cited(text: &str) -> Option<&str> {
    let token = text
        .split_whitespace()
        .next()?
        .trim_end_matches([',', ';', '.']);
    reference_location(token).map(|_| token)
}

/// Exclude the words of the shared path from the claim overlap.
fn claim_words(finding: &Finding) -> BTreeSet<String> {
    let path = finding
        .where_
        .as_deref()
        .and_then(reference_location)
        .map(|(path, _)| words(path))
        .unwrap_or_default();
    let claim = format!("{} {}", finding.title, finding.text);
    let mut found = words(&claim);
    found.retain(|word| !path.contains(word));
    found
}

fn words(text: &str) -> BTreeSet<String> {
    let lower = text.to_lowercase();
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| word.chars().count() >= 3)
        .filter(|word| !word.chars().all(|c| c.is_ascii_digit()))
        .filter(|word| !STOP_WORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// At least [`MIN_SHARED`] shared words, and at least [`SHARE`] of the smaller set shared.
fn similar(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    let shared = a.intersection(b).count();
    let smaller = a.len().min(b.len());
    let (part, whole) = SHARE;
    shared >= MIN_SHARED && shared * whole >= smaller * part
}

#[cfg(test)]
#[path = "same_tests.rs"]
mod tests;
