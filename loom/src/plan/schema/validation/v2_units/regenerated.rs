//! The plan's `regenerated` entries: paths, command and working directory, and no unit's
//! `owns` naming what a command writes.

use super::super::super::types::{LoomMetadata, ValidationError};
use super::super::super::types_v2::RegeneratedPath;
use super::super::v2_fields::path_problem;
use super::{root_of, strip};
use crate::plan::regenerated::is_regenerated;

/// Check each entry's paths, command and `working_dir`.
pub(super) fn push_entry_problems(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    for (idx, entry) in metadata.loom.regenerated.iter().enumerate() {
        let messages = entry_problems(idx + 1, entry);
        errors.extend(messages.into_iter().map(|message| ValidationError {
            message,
            stage_id: None,
        }));
    }
}

fn entry_problems(n: usize, entry: &RegeneratedPath) -> Vec<String> {
    let mut messages = Vec::new();
    if entry.paths.is_empty() {
        messages.push(format!("regenerated entry #{n} has no paths"));
    }
    if entry.command.trim().is_empty() {
        messages.push(format!("regenerated entry #{n} has a blank command"));
    }
    if let Some(problem) = path_problem(&entry.working_dir) {
        let shown = strip(&entry.working_dir);
        messages.push(format!(
            "regenerated entry #{n} working_dir '{shown}' {problem}"
        ));
    }
    for path in &entry.paths {
        let problem = if path.trim().is_empty() {
            Some("is blank")
        } else {
            path_problem(path).or_else(|| {
                let invalid = glob::Pattern::new(path).is_err();
                invalid.then_some("is not a valid glob")
            })
        };
        if let Some(problem) = problem {
            let shown = strip(path);
            messages.push(format!("regenerated entry #{n} path '{shown}' {problem}"));
        }
    }
    messages
}

/// Check that no unit lists a path covered by a plan `regenerated` entry in `owns`.
pub(super) fn push_owned_problems(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    for stage in &metadata.loom.stages {
        for unit in &stage.units {
            for entry in unit.owns.iter().filter(|e| !e.trim().is_empty()) {
                let root = root_of(&stage.working_dir, entry);
                let Some(glob) = covering_glob(&root, &metadata.loom.regenerated) else {
                    continue;
                };
                let (g, u, s, t) = (strip(glob), strip(&unit.id), strip(&stage.id), strip(entry));
                errors.push(ValidationError {
                    message: format!(
                        "regenerated path '{g}' is owned by unit '{u}' of stage '{s}' as '{t}'; \
                         list it in the stage's `files:` and drop it from `owns`"
                    ),
                    stage_id: Some(stage.id.clone()),
                });
            }
        }
    }
}

/// The first regenerated path of the plan that covers `path`.
fn covering_glob<'a>(path: &str, entries: &'a [RegeneratedPath]) -> Option<&'a String> {
    let globs = entries.iter().flat_map(|entry| &entry.paths);
    globs.filter(|glob| !glob.trim().is_empty()).find(|glob| {
        let alone = RegeneratedPath {
            paths: vec![(*glob).clone()],
            command: String::new(),
            working_dir: String::new(),
        };
        is_regenerated(path, &[alone])
    })
}
