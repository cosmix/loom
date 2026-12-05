//! Scoped reviews: a report may name the files it covered (`scope`). Only those
//! files and the base must then be unchanged since the reviewer started.

use crate::verify::review::fingerprint::ChangeFingerprint;
use crate::verify::review::report::ParsedReview;

/// `parsed` unchanged, or `Err(reason)` when its scope names a file that is not
/// in `reviewed.files` (the files the stage had changed when the reviewer
/// started): the round is then malformed.
pub(super) fn validate(
    parsed: Result<ParsedReview, String>,
    reviewed: &ChangeFingerprint,
) -> Result<ParsedReview, String> {
    let review = parsed?;
    let unknown = review
        .scope
        .iter()
        .flatten()
        .find(|path| !reviewed.files.contains_key(*path));
    match unknown {
        Some(path) => Err(format!(
            "scope names {path:?}, which the stage had not changed when the review started"
        )),
        None => Ok(review),
    }
}

/// Whether everything `parsed` covers is as the reviewer saw it: its scope for a
/// scoped report, the whole change for any other, a malformed one included.
pub(super) fn intact(
    parsed: &Result<ParsedReview, String>,
    reviewed: &ChangeFingerprint,
    current: &ChangeFingerprint,
) -> bool {
    match parsed
        .as_ref()
        .ok()
        .and_then(|review| review.scope.as_ref())
    {
        Some(scope) => scope_intact(scope, reviewed, current),
        None => current == reviewed,
    }
}

/// Whether `current` still has the base and every scope file of `reviewed`, with
/// the same digest. A moved base changes what every digest is measured against.
pub(super) fn scope_intact(
    scope: &[String],
    reviewed: &ChangeFingerprint,
    current: &ChangeFingerprint,
) -> bool {
    current.base == reviewed.base
        && scope
            .iter()
            .all(|path| current.files.get(path) == reviewed.files.get(path))
}
