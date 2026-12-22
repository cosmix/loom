//! The unit rules of a version 2 plan (decisions V1 and V6): required units on
//! standard stages, unit ids, `after` ordering, brief paths, `owns` containment
//! and disjointness, lane provider licensing, `waive`, and `regenerated` paths.

use std::collections::{HashMap, HashSet, VecDeque};

use super::super::{
    detect::detect_stage_type,
    structural_checks::glob_scope::{
        glob_prefixes_overlap, matches_declared_files, normalize_path,
    },
    structural_checks::transitive_dependencies,
    types::{Implementer, LoomMetadata, StageDefinition, StageType, UnitSpec, ValidationError},
    types_v2::RegeneratedPath,
};
use super::v2_fields::path_problem;
use crate::models::dispute::{strip_control, truncate_to_byte_limit};
use crate::plan::regenerated::{from_root, is_regenerated};
use crate::planning::kinds::is_slug_chars;

const MAX_UNIT_ID_BYTES: usize = 64;

const CONVERSION_HINT: &str = "To convert a plan written with worker tables, load the \
    plan-writer skill (/loom-plan-writer) and follow its reference \
    references/converting-worker-tables.md; `loom install-assets` installs the skill.";

struct OwnedEntry<'a> {
    stage_idx: usize,
    unit_idx: usize,
    stage_id: &'a str,
    unit_id: &'a str,
    root_entry: String,
    raw_entry: &'a str,
}

/// Strip control characters from untrusted plan text before printing it in a message.
pub(super) fn strip(s: &str) -> String {
    strip_control(s, &[])
}

/// Run all version 2 unit, waive, and regenerated-path rules for `metadata`.
pub(super) fn push_unit_problems(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    let stages = &metadata.loom.stages;
    let by_id: HashMap<&str, usize> = stages
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();
    let stage_deps: Vec<HashSet<usize>> = (0..stages.len())
        .map(|idx| transitive_dependencies(idx, stages, &by_id))
        .collect();

    let (mut ids, mut owners, mut hinted) = (HashMap::new(), Vec::new(), false);
    for (stage_idx, stage) in stages.iter().enumerate() {
        let mut messages = Vec::new();
        units_required(stage, &mut hinted, &mut messages);
        id_problems(stage, &mut ids, &mut messages);
        after_problems(stage, &mut messages);
        brief_problems(stage, &mut messages);
        owns_problems(stage, stage_idx, &stage_deps, &mut owners, &mut messages);
        lane_problems(stage, &mut messages);
        waive_problems(stage, &mut messages);
        errors.extend(messages.into_iter().map(|message| ValidationError {
            message,
            stage_id: Some(stage.id.clone()),
        }));
    }
    regenerated_problems(metadata, errors);
    regenerated_listed_problems(metadata, errors);
}

/// Every standard stage needs at least one unit; the first such error appends `CONVERSION_HINT`.
fn units_required(stage: &StageDefinition, hinted: &mut bool, messages: &mut Vec<String>) {
    if detect_stage_type(stage) != StageType::Standard || !stage.units.is_empty() {
        return;
    }
    let mut msg = "stage requires at least one unit (units: with id, owns, brief, lane); \
                   a standard stage may not run without them"
        .to_string();
    if !std::mem::replace(hinted, true) {
        msg.push(' ');
        msg.push_str(CONVERSION_HINT);
    }
    messages.push(msg);
}

/// Check unit id format, byte length, and plan-wide uniqueness.
fn id_problems<'a>(
    stage: &'a StageDefinition,
    ids: &mut HashMap<&'a str, &'a str>,
    messages: &mut Vec<String>,
) {
    for unit in &stage.units {
        let stripped = strip(&unit.id);
        if !is_slug_chars(&unit.id) {
            messages.push(format!(
                "unit id '{stripped}' must match ^[a-z0-9][a-z0-9-]*$"
            ));
        }
        if unit.id.len() > MAX_UNIT_ID_BYTES {
            let shown = truncate_to_byte_limit(&stripped, MAX_UNIT_ID_BYTES);
            messages.push(format!("unit id '{shown}' is longer than 64 bytes"));
        }
        if let Some(first_stage) = ids.get(unit.id.as_str()) {
            let first = strip(first_stage);
            messages.push(format!(
                "unit id '{stripped}' is also used by stage '{first}'"
            ));
        } else {
            ids.insert(unit.id.as_str(), stage.id.as_str());
        }
    }
}

/// Check `after` references for self-edges, unknown targets, and cycles.
fn after_problems(stage: &StageDefinition, messages: &mut Vec<String>) {
    let known: HashSet<&str> = stage.units.iter().map(|u| u.id.as_str()).collect();
    let mut edges: HashMap<&str, Vec<&str>> = HashMap::new();
    for unit in &stage.units {
        let uid = strip(&unit.id);
        for dep in &unit.after {
            if dep == &unit.id {
                messages.push(format!("unit '{uid}' lists itself in after"));
            } else if !known.contains(dep.as_str()) {
                let d = strip(dep);
                messages.push(format!(
                    "unit '{uid}' after entry '{d}' names no unit of this stage"
                ));
            } else {
                edges.entry(&unit.id).or_default().push(dep);
            }
        }
    }
    peel_after_cycle(stage, &edges, messages);
}

/// Peel units with no remaining `after` edges and units referenced by none; remaining units cycle.
fn peel_after_cycle(
    stage: &StageDefinition,
    edges: &HashMap<&str, Vec<&str>>,
    messages: &mut Vec<String>,
) {
    let mut remaining: HashSet<&str> = stage.units.iter().map(|u| u.id.as_str()).collect();
    loop {
        let before = remaining.len();
        remaining = remaining
            .iter()
            .copied()
            .filter(|id| {
                edges
                    .get(id)
                    .is_some_and(|ds| ds.iter().any(|d| remaining.contains(d)))
            })
            .collect();
        let referenced: HashSet<&str> = remaining
            .iter()
            .flat_map(|id| edges.get(id).into_iter().flatten().copied())
            .filter(|dep| remaining.contains(dep))
            .collect();
        remaining.retain(|id| referenced.contains(id));
        if remaining.len() == before {
            break;
        }
    }
    let mut cycle = stage
        .units
        .iter()
        .map(|u| u.id.as_str())
        .filter(|id| remaining.contains(id));
    if let Some(first) = cycle.next() {
        if let Some(second) = cycle.find(|id| *id != first) {
            let (a, b) = (strip(first), strip(second));
            messages.push(format!("units '{a}' and '{b}' form an after cycle"));
        }
    }
}

/// Check that every unit `brief` is a non-blank relative path inside the repository.
fn brief_problems(stage: &StageDefinition, messages: &mut Vec<String>) {
    for unit in &stage.units {
        if unit.brief.trim().is_empty() || path_problem(&unit.brief).is_some() {
            let (uid, brief) = (strip(&unit.id), strip(&unit.brief));
            messages.push(format!(
                "unit '{uid}' brief '{brief}' must be a relative path inside the repository"
            ));
        }
    }
}

/// Transitive `after` closure over `units`, ignoring self and unknown ids.
fn after_closure(units: &[UnitSpec]) -> Vec<HashSet<usize>> {
    let by_id: HashMap<&str, usize> = units
        .iter()
        .enumerate()
        .map(|(i, u)| (u.id.as_str(), i))
        .collect();
    (0..units.len())
        .map(|start| {
            let (mut visited, mut queue) = (HashSet::new(), VecDeque::from([start]));
            while let Some(cur) = queue.pop_front() {
                for dep in &units[cur].after {
                    if let Some(&i) = by_id.get(dep.as_str()) {
                        if i != cur && i != start && visited.insert(i) {
                            queue.push_back(i);
                        }
                    }
                }
            }
            visited
        })
        .collect()
}

/// Check `owns` entries for blanks, stage `files:` containment, and intra-/cross-stage overlap.
fn owns_problems<'a>(
    stage: &'a StageDefinition,
    stage_idx: usize,
    stage_deps: &[HashSet<usize>],
    owners: &mut Vec<OwnedEntry<'a>>,
    messages: &mut Vec<String>,
) {
    let unit_deps = after_closure(&stage.units);
    for (unit_idx, unit) in stage.units.iter().enumerate() {
        for entry in &unit.owns {
            if entry.trim().is_empty() {
                messages.push(format!("unit '{}' has a blank owns entry", strip(&unit.id)));
                continue;
            }
            let covered = normalize_path(entry)
                .is_some_and(|path| matches_declared_files(&path, &stage.files));
            if !covered {
                let (uid, raw) = (strip(&unit.id), strip(entry));
                messages.push(format!(
                    "unit '{uid}' owns '{raw}', which is outside the stage's files"
                ));
            }
            let current = OwnedEntry {
                stage_idx,
                unit_idx,
                stage_id: &stage.id,
                unit_id: &unit.id,
                root_entry: root_of(&stage.working_dir, entry),
                raw_entry: entry,
            };
            check_entry_overlaps(&current, stage_deps, &unit_deps, owners, messages);
            owners.push(current);
        }
    }
}

/// An `owns` entry from the repository root, normalized as containment reads it. An entry
/// that does not normalize on its own may still resolve under `working_dir`.
fn root_of(working_dir: &str, entry: &str) -> String {
    let path = normalize_path(entry).unwrap_or_else(|| entry.trim().to_string());
    from_root(working_dir, &path)
}

/// Compare `current` against earlier units in the same stage and in earlier stages.
fn check_entry_overlaps(
    current: &OwnedEntry<'_>,
    stage_deps: &[HashSet<usize>],
    unit_deps: &[HashSet<usize>],
    owners: &[OwnedEntry<'_>],
    messages: &mut Vec<String>,
) {
    for owner in owners {
        let same_stage = owner.stage_idx == current.stage_idx;
        if same_stage && owner.unit_idx == current.unit_idx {
            continue;
        }
        let (deps, a, b) = if same_stage {
            (unit_deps, current.unit_idx, owner.unit_idx)
        } else {
            (stage_deps, current.stage_idx, owner.stage_idx)
        };
        if deps[a].contains(&b)
            || deps[b].contains(&a)
            || !glob_prefixes_overlap(&current.root_entry, &owner.root_entry)
        {
            continue;
        }
        let (u, x) = (strip(current.unit_id), strip(current.raw_entry));
        let (v, e) = (strip(owner.unit_id), strip(owner.raw_entry));
        let tail = if same_stage {
            "of the same stage; neither unit waits for the other".to_string()
        } else {
            let s2 = strip(owner.stage_id);
            format!("of stage '{s2}'; neither stage depends on the other")
        };
        messages.push(format!(
            "unit '{u}' owns '{x}', which overlaps '{e}' owned by unit '{v}' {tail}"
        ));
    }
}

/// Check that every unit's lane provider is listed in the stage's `implementers`.
fn lane_problems(stage: &StageDefinition, messages: &mut Vec<String>) {
    for unit in &stage.units {
        let provider = unit.lane.provider();
        let listed = match provider {
            Implementer::Claude => stage.implementers.includes_claude(),
            Implementer::Codex => stage.implementers.includes_codex(),
            Implementer::Agy => stage.implementers.includes_agy(),
        };
        if !listed {
            let (u, l) = (strip(&unit.id), strip(unit.lane.as_str()));
            messages.push(format!(
                "unit '{u}' lane '{l}' runs on provider {provider}, which the stage's \
                 implementers does not list"
            ));
        }
    }
}

/// Check that every `waive` entry has a non-blank path and reason.
fn waive_problems(stage: &StageDefinition, messages: &mut Vec<String>) {
    for (idx, entry) in stage.waive.iter().enumerate() {
        let number = idx + 1;
        if entry.path.trim().is_empty() {
            messages.push(format!("waive entry #{number} has a blank path"));
        }
        if entry.reason.trim().is_empty() {
            let path = strip(&entry.path);
            messages.push(format!("waive entry '{path}' has a blank reason"));
        }
    }
}

/// Check plan-level `regenerated` entries for paths, command, and relative paths.
fn regenerated_problems(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    let mut push = |message| {
        errors.push(ValidationError {
            message,
            stage_id: None,
        })
    };
    for (idx, entry) in metadata.loom.regenerated.iter().enumerate() {
        let n = idx + 1;
        if entry.paths.is_empty() {
            push(format!("regenerated entry #{n} has no paths"));
        }
        if entry.command.trim().is_empty() {
            push(format!("regenerated entry #{n} has a blank command"));
        }
        for path in &entry.paths {
            let shown = strip(path);
            if path.trim().is_empty() {
                push(format!("regenerated entry #{n} path '{shown}' is blank"));
            } else if let Some(problem) = path_problem(path) {
                push(format!("regenerated entry #{n} path '{shown}' {problem}"));
            }
        }
    }
}

/// Check that no unit lists a path covered by a plan `regenerated` glob in `owns`.
fn regenerated_listed_problems(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    if metadata.loom.regenerated.is_empty() {
        return;
    }
    for stage in &metadata.loom.stages {
        for unit in &stage.units {
            for entry in unit.owns.iter().filter(|e| !e.trim().is_empty()) {
                let root = root_of(&stage.working_dir, entry);
                let found = metadata
                    .loom
                    .regenerated
                    .iter()
                    .flat_map(|e| &e.paths)
                    .filter(|g| !g.trim().is_empty())
                    .find(|g| {
                        let p = RegeneratedPath {
                            paths: vec![(*g).clone()],
                            command: String::new(),
                            working_dir: String::new(),
                        };
                        is_regenerated(&root, &[p])
                    });
                if let Some(glob) = found {
                    let (g, u, s, t) =
                        (strip(glob), strip(&unit.id), strip(&stage.id), strip(entry));
                    errors.push(ValidationError {
                        message: format!(
                            "regenerated path '{g}' is owned by unit '{u}' of stage '{s}' as '{t}'"
                        ),
                        stage_id: Some(stage.id.clone()),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "v2_units_tests.rs"]
mod tests;
