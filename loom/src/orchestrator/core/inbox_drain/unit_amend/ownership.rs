//! Which paths an amended `owns` may name: inside the stage's `files:`, and
//! outside every unit the amended one may run beside.

use std::path::{Component, Path};

use crate::models::stage::{Stage, UnitSpec};
use crate::unit_claims::waits_for;

use super::clean;

const WILDCARDS: [char; 3] = ['*', '?', '['];

/// `entry` without `.` components and doubled slashes, so two spellings of one
/// path compare equal; `None` for an absolute path, a `..` or a backslash.
pub(super) fn normalize_entry(entry: &str) -> Option<String> {
    if entry.contains('\\') {
        return None;
    }
    let mut parts = Vec::new();
    for component in Path::new(entry).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str()?),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub(super) fn check_owns_inside(stage: &Stage, owns: &[String]) -> Result<(), String> {
    let outside = owns
        .iter()
        .find(|entry| normalize_entry(entry).is_none_or(|path| !is_inside(&path, &stage.files)));
    match outside {
        Some(entry) => Err(format!(
            "owns '{}' is outside the files of stage '{}'",
            clean(entry),
            clean(&stage.id)
        )),
        None => Ok(()),
    }
}

/// A glob is never matched as if it were a path: `a?b.rs` matches the pattern
/// `a*b.rs` while the glob `a?b.rs` covers more. It counts as inside only when
/// `files:` names it or it lies under a `dir/**` entry.
fn is_inside(entry: &str, declared_files: &[String]) -> bool {
    if is_glob(entry) {
        declared_files
            .iter()
            .filter_map(|pattern| normalize_entry(pattern))
            .any(|pattern| entry == pattern || lies_under(entry, &pattern))
    } else {
        matches_declared_files(entry, declared_files)
    }
}

fn is_glob(entry: &str) -> bool {
    entry.contains(WILDCARDS)
}

fn lies_under(entry: &str, pattern: &str) -> bool {
    pattern == "**"
        || pattern
            .strip_suffix("**")
            .is_some_and(|directory| directory.ends_with('/') && entry.starts_with(directory))
}

/// Copied from `plan/schema/structural_checks/worker_table.rs`, where it is
/// private and reads worker-table cells.
fn matches_declared_files(path: &str, declared_files: &[String]) -> bool {
    declared_files
        .iter()
        .filter_map(|pattern| normalize_entry(pattern))
        .any(|pattern| path == pattern || glob_matches(&pattern, path))
}

fn glob_matches(pattern: &str, path: &str) -> bool {
    glob::Pattern::new(pattern).is_ok_and(|pattern| pattern.matches(path))
}

/// Whether `path` is `directory` or lies below it.
fn holds(directory: &str, path: &str) -> bool {
    path.strip_prefix(directory)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A literal against a glob: the glob matches it, or it is a directory holding
/// the directories the glob spells out before its first wildcard.
fn literal_meets_glob(literal: &str, pattern: &str) -> bool {
    let prefix = pattern.split(WILDCARDS).next().unwrap_or_default();
    glob_matches(pattern, literal)
        || prefix
            .rsplit_once('/')
            .is_some_and(|(directory, _)| holds(literal, directory))
}

/// Two globs are not intersected: they collide when either's text before the
/// first wildcard starts the other's, mid-component included.
fn globs_meet(a: &str, b: &str) -> bool {
    let prefix_a = a.split(WILDCARDS).next().unwrap_or_default();
    let prefix_b = b.split(WILDCARDS).next().unwrap_or_default();
    prefix_a.starts_with(prefix_b)
        || prefix_b.starts_with(prefix_a)
        || glob_matches(a, b)
        || glob_matches(b, a)
}

fn entries_collide(a: &str, b: &str) -> bool {
    match (is_glob(a), is_glob(b)) {
        (false, false) => holds(a, b) || holds(b, a),
        (false, true) => literal_meets_glob(a, b),
        (true, false) => literal_meets_glob(b, a),
        (true, true) => globs_meet(a, b),
    }
}

fn normalized(entries: &[String]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| normalize_entry(entry).unwrap_or_else(|| entry.clone()))
        .collect()
}

/// Refuse a path `unit` does not already own that reaches into a unit which may
/// run beside it. A unit ordered with it through `after` hands the path over, as
/// in the plan. `units` are the effective ones, earlier amendments applied.
pub(super) fn check_owns_collide(
    units: &[UnitSpec],
    unit: &UnitSpec,
    owns: &[String],
) -> Result<(), String> {
    let held: Vec<String> = units
        .iter()
        .filter(|current| current.id == unit.id)
        .flat_map(|current| normalized(&current.owns))
        .collect();
    let added: Vec<(&String, String)> = owns
        .iter()
        .zip(normalized(owns))
        .filter(|(_, path)| !held.contains(path))
        .collect();
    let others = units.iter().filter(|other| {
        other.id != unit.id
            && !waits_for(units, &unit.id, &other.id)
            && !waits_for(units, &other.id, &unit.id)
    });
    for other in others {
        let taken = normalized(&other.owns);
        let collision = added
            .iter()
            .find(|(_, path)| taken.iter().any(|theirs| entries_collide(path, theirs)));
        if let Some((entry, _)) = collision {
            return Err(format!(
                "owns '{}' is already owned by unit '{}'",
                clean(entry),
                clean(&other.id)
            ));
        }
    }
    Ok(())
}
