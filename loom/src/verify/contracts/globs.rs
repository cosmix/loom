//! How a plan's file globs match a path.
//!
//! A bracketed component has two readings: a character class (`f[0-9].json`)
//! or part of a name (`app/[id]/**`, a dynamic route directory). Which one an
//! author means cannot be told from the glob, so both match. Everything that
//! compares a path with a `harness`, `files`, `owns` or `regenerated` glob goes
//! through this module, so no two of them disagree.

use std::path::Path;

use glob::{MatchOptions, Pattern};

use super::normalize;

const GLOB_OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// The readings of `pattern`: as written, and with every bracket matching only
/// itself when it holds one.
fn readings(pattern: &str) -> impl Iterator<Item = String> {
    let literal = pattern.contains(['[', ']']).then(|| {
        pattern
            .chars()
            .map(|ch| match ch {
                '[' => "[[]".to_string(),
                ']' => "[]]".to_string(),
                other => other.to_string(),
            })
            .collect()
    });
    std::iter::once(pattern.to_string()).chain(literal)
}

/// Whether `path` matches one of `globs` in either reading, each glob in
/// [`normalize`]d form: `./tests/**` is `tests/**`. `*` stays inside one path
/// component.
pub fn harness_matches(path: &str, globs: &[String]) -> bool {
    globs.iter().any(|glob| {
        readings(&normalize(glob))
            .any(|form| Pattern::new(&form).is_ok_and(|form| form.matches_with(path, GLOB_OPTIONS)))
    })
}

/// Whether `pattern` matches `path` in either reading, where `*` also crosses
/// a `/`.
pub(crate) fn pattern_matches(pattern: &str, path: &str) -> bool {
    readings(pattern).any(|form| Pattern::new(&form).is_ok_and(|form| form.matches(path)))
}

/// Whether a match of `glob` can lie below `dir`: each component of `dir`
/// matches the glob's at the same depth, in either reading, up to a `**`, and
/// one more is left for the file. A component that is no pattern of its own
/// counts as matching.
pub(super) fn may_hold_match(dir: &Path, glob: &str) -> bool {
    let mut parts = glob.split('/').filter(|part| !matches!(*part, "" | "."));
    for component in dir.components() {
        let name = component.as_os_str().to_string_lossy();
        match parts.next() {
            None => return false,
            Some("**") => return true,
            Some(part) => {
                let matches = readings(part).any(|form| {
                    Pattern::new(&form).map_or(true, |form| form.matches_with(&name, GLOB_OPTIONS))
                });
                if !matches {
                    return false;
                }
            }
        }
    }
    parts.next().is_some()
}
