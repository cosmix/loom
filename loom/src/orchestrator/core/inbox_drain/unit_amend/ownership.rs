//! Which paths an amended `owns` may name: inside the stage's `files:`, outside
//! every unit the amended one may run beside, and no regenerated path.

use std::path::{Component, Path};

use crate::models::stage::{Stage, UnitSpec};
use crate::plan::regenerated::{from_root, is_regenerated};
use crate::plan::schema::{
    is_wild, literal_prefix, matches_declared_files, normalize_path, RegeneratedPath,
};
use crate::unit_claims::waits_for;
use crate::verify::contracts::globs::pattern_matches;

use super::clean;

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

/// What `unit` already owns among the effective `units`, in normal form.
fn held_by(units: &[UnitSpec], unit: &UnitSpec) -> Vec<String> {
    units
        .iter()
        .filter(|current| current.id == unit.id)
        .flat_map(|current| normalized(&current.owns))
        .collect()
}

/// Refuse a path outside the stage's `files:` that `unit` does not already own: `loom plan
/// verify` accepted what it holds, and `--owns` replaces the whole list.
pub(super) fn check_owns_inside(
    stage: &Stage,
    units: &[UnitSpec],
    unit: &UnitSpec,
    owns: &[String],
) -> Result<(), String> {
    let held = held_by(units, unit);
    let outside = owns.iter().zip(normalized(owns)).find(|(entry, path)| {
        !held.contains(path)
            && normalize_entry(entry).is_none_or(|path| !is_inside(&path, &stage.files))
    });
    match outside {
        Some((entry, _)) => Err(format!(
            "owns '{}' is outside the files of stage '{}'",
            clean(entry),
            clean(&stage.id)
        )),
        None => Ok(()),
    }
}

/// Refuse a path one of the plan's `regenerated` entries covers and `unit` does not already
/// own: a command writes it, so `loom plan verify` lets no unit own it either.
pub(super) fn check_owns_regenerated(
    stage: &Stage,
    units: &[UnitSpec],
    unit: &UnitSpec,
    owns: &[String],
    regenerated: &[RegeneratedPath],
) -> Result<(), String> {
    let held = held_by(units, unit);
    let working_dir = stage.working_dir.as_deref().unwrap_or(".");
    let covered = owns.iter().zip(normalized(owns)).find(|(_, path)| {
        !held.contains(path) && is_regenerated(&from_root(working_dir, path), regenerated)
    });
    match covered {
        Some((entry, _)) => Err(format!(
            "owns '{}' is a regenerated path of the plan: a command writes it and no unit owns it",
            clean(entry)
        )),
        None => Ok(()),
    }
}

/// A glob is never matched as if it were a path: `a?b.rs` matches the pattern
/// `a*b.rs` while the glob `a?b.rs` covers more. It counts as inside only when
/// `files:` names it or it lies under a `dir/**` entry.
fn is_inside(entry: &str, declared_files: &[String]) -> bool {
    if is_wild(entry) {
        declared_files
            .iter()
            .filter_map(|pattern| normalize_entry(pattern))
            .any(|pattern| entry == pattern || lies_under(entry, &pattern))
    } else {
        matches_declared_files(entry, declared_files)
    }
}

fn lies_under(entry: &str, pattern: &str) -> bool {
    pattern == "**"
        || pattern
            .strip_suffix("**")
            .is_some_and(|directory| directory.ends_with('/') && entry.starts_with(directory))
}

/// Whether `path` is `directory` or lies below it.
fn holds(directory: &str, path: &str) -> bool {
    path.strip_prefix(directory)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A literal against a glob: the glob matches it, or it is a directory holding
/// the directories the glob spells out before its first wildcard.
fn literal_meets_glob(literal: &str, pattern: &str) -> bool {
    pattern_matches(pattern, literal)
        || literal_prefix(pattern)
            .rsplit_once('/')
            .is_some_and(|(directory, _)| holds(literal, directory))
}

/// Two globs are not intersected: they collide when either's text before the
/// first wildcard starts the other's, mid-component included.
fn globs_meet(a: &str, b: &str) -> bool {
    let prefix_a = literal_prefix(a);
    let prefix_b = literal_prefix(b);
    prefix_a.starts_with(prefix_b)
        || prefix_b.starts_with(prefix_a)
        || pattern_matches(a, b)
        || pattern_matches(b, a)
}

fn entries_collide(a: &str, b: &str) -> bool {
    match (is_wild(a), is_wild(b)) {
        (false, false) => {
            holds(a, b) || holds(b, a) || pattern_matches(a, b) || pattern_matches(b, a)
        }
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
    let held = held_by(units, unit);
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
        // A plan entry may spell its path through `..`, which `normalize_entry` leaves as is.
        let taken: Vec<String> = other
            .owns
            .iter()
            .map(|entry| normalize_path(entry).unwrap_or_else(|| entry.clone()))
            .collect();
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
