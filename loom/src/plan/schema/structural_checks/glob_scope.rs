//! File-glob helpers shared by the overlap check, the plan shape and the unit rules.

use std::path::Path;

use crate::fs::lexical::normalize_lexically;
use crate::plan::regenerated::{from_root, is_regenerated};
use crate::plan::schema::{RegeneratedPath, StageDefinition};
use crate::verify::contracts::globs::pattern_matches;

/// Whether `entry` is a glob. A `[` alone does not make one: `app/[id]` is a directory name.
pub(crate) fn is_wild(entry: &str) -> bool {
    entry.contains(['*', '?'])
}

/// The text of `pattern` before its first `*` or `?`; the whole entry when it has neither. A
/// `[...]` component ahead of the wildcard is literal text, and a `[` in the wildcard's own
/// component ends the prefix.
pub(crate) fn literal_prefix(pattern: &str) -> &str {
    let Some(wild) = pattern.find(['*', '?']) else {
        return pattern;
    };
    let component = pattern[..wild].rfind('/').map_or(0, |slash| slash + 1);
    let end = pattern[component..wild]
        .find('[')
        .map_or(wild, |bracket| component + bracket);
    &pattern[..end]
}

/// Whether `pattern` matches the literal entry `literal`. A `pattern` without `*` and `?` can
/// still hold a character class: `f[0-9].py` matches `f1.py`.
fn glob_reaches(pattern: &str, literal: &str) -> bool {
    !is_wild(literal) && pattern_matches(pattern, literal.trim_end_matches('/'))
}

/// Two entries overlap when one's literal prefix is a path-component-wise prefix of the
/// other's (equal, or one equals the other plus `/` plus more), or one matches the other,
/// literal, entry.
pub(crate) fn glob_prefixes_overlap(p1: &str, p2: &str) -> bool {
    let a = literal_prefix(p1).trim_end_matches('/');
    let b = literal_prefix(p2).trim_end_matches('/');
    // An empty literal prefix (e.g. "**/*.rs", where the wildcard starts
    // the pattern) means the match set is not bounded by any directory, so
    // it is treated as overlapping everything - "" is not a "/"-joined
    // prefix of a non-empty path, so the component-wise comparison below
    // would otherwise call it disjoint. This is deliberately conservative:
    // the heuristic compares directory prefixes only, never extensions, so
    // "**/*.rs" and "**/*.md" still warn even though they match no files in
    // common. A missed overlap costs a stage its work in a merge conflict;
    // a spurious warning costs a plan author one glance - do not "fix" this.
    if a.is_empty() || b.is_empty() {
        return true;
    }
    a == b
        || a.starts_with(&format!("{b}/"))
        || b.starts_with(&format!("{a}/"))
        || glob_reaches(p1, p2)
        || glob_reaches(p2, p1)
}

/// Stage-relative entries from different directories need a common root for comparison.
pub(super) fn file_entries_overlap(p1: &str, p2: &str, dir1: &str, dir2: &str) -> bool {
    if dir1 == dir2 {
        return glob_prefixes_overlap(p1, p2);
    }
    glob_prefixes_overlap(&from_root(dir1, p1), &from_root(dir2, p2))
}

pub(crate) fn matches_declared_files(path: &str, declared_files: &[String]) -> bool {
    declared_files
        .iter()
        .filter_map(|pattern| normalize_path(pattern))
        .any(|pattern| path == pattern || pattern_matches(&pattern, path))
}

/// `entry` of a `files:` or `owns:` list, trimmed and lexically normalized; `None` when
/// nothing is left or a `..` climbs above the start. Every other character is literal.
pub(crate) fn normalize_path(entry: &str) -> Option<String> {
    normalize_lexically(Path::new(entry.trim())).and_then(|path| {
        let text = path.to_string_lossy().into_owned();
        (!text.is_empty()).then_some(text)
    })
}

pub(crate) fn counted_files<'a>(
    stage: &'a StageDefinition,
    regenerated: &[RegeneratedPath],
) -> Vec<&'a String> {
    stage
        .files
        .iter()
        .filter(|entry| !is_regenerated(&from_root(&stage.working_dir, entry), regenerated))
        .collect()
}

#[cfg(test)]
#[path = "glob_scope_tests.rs"]
mod tests;
