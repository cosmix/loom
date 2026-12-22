//! Plan YAML schema validation

use std::collections::HashSet;
use std::path::Path;

use super::structural_checks::check_file_ownership;
use super::structural_checks::declared_skills::check_declared_skills;
use super::types::{LoomMetadata, StageDefinition, ValidationError};
use super::types_v2::RegeneratedPath;
use crate::fs::docs_root::{docs_root_for, DocsRoot};

pub(crate) mod acceptance_command;
pub(crate) mod base_tree;
pub(super) mod criterion_hazards;
mod dependency_cycles;
mod goal_checks;
mod knowledge_recommendations;
#[cfg(test)]
mod order_contract_tests;
mod path_checks;
mod plan_rules;
mod preflight_commands;
mod preflight_stage;
mod sandbox_rules;
mod search_args;
mod stage_content_rules;
mod stage_rules;
pub(super) mod v2_fields;
pub(crate) mod v2_lints;
mod v2_units;
mod v2_units_warn;
mod wiring_warnings;

pub use knowledge_recommendations::check_knowledge_recommendations;
pub use sandbox_rules::check_sandbox_recommendations;
pub use wiring_warnings::check_cross_stage_wiring_coverage;

/// Validate the loom metadata.
pub fn validate(metadata: &LoomMetadata) -> Result<(), Vec<ValidationError>> {
    let mut errors = Vec::new();
    let stages = &metadata.loom.stages;
    let stage_ids: HashSet<_> = stages.iter().map(|stage| &stage.id).collect();
    plan_rules::push_plan_errors(metadata, &stage_ids, &mut errors);

    for stage in stages {
        if !stage_rules::push_stage_errors(stage, &stage_ids, &mut errors) {
            continue;
        }
        goal_checks::push_goal_check_errors(stage, stages, &mut errors);
        stage_rules::push_late_stage_errors(stage, &mut errors);
    }

    for (stage_id, message) in check_declared_skills(stages).errors {
        let stage_id = Some(stage_id);
        errors.push(ValidationError { message, stage_id });
    }

    dependency_cycles::finish(stages, errors)
}

/// The docs root the plan lints name: the repo's own, or the default when there is no repo
/// root. A root that cannot be resolved falls back to the default and adds one warning
/// naming the error.
pub(super) fn lint_docs_root(repo_root: Option<&Path>, warnings: &mut Vec<String>) -> DocsRoot {
    let Some(root) = repo_root.filter(|root| !root.as_os_str().is_empty()) else {
        return DocsRoot::default();
    };
    docs_root_for(root).unwrap_or_else(|error| {
        warnings.push(format!(
            "The docs root of {} cannot be resolved ({error:#}); the plan lints assume `doc`.",
            root.display()
        ));
        DocsRoot::default()
    })
}

/// [`validate_structural_preflight_with`] for a plan that declares no regenerated paths.
#[cfg(test)]
pub fn validate_structural_preflight(
    stages: &[StageDefinition],
    repo_root: Option<&Path>,
) -> Vec<String> {
    validate_structural_preflight_with(stages, repo_root, &[])
}

/// Validate structural aspects of the plan before execution (pre-flight checks).
///
/// Returns a list of warning messages for issues that don't prevent execution but
/// may indicate problems:
/// - Regex patterns in wiring are syntactically valid (errors handled in validate())
/// - Path traversal patterns (errors handled in validate())
/// - working_dir prefix redundancy in acceptance criteria
/// - Overly broad patterns in wiring checks
/// - Build tool config file mismatches
/// - Double-path artifacts and wiring sources
/// - Acceptance criteria invoking resources the worktree sandbox cannot grant
///   (`loom map`, `loom knowledge context`, or a host daemon like tmux/docker)
/// - Warning-level hazards in acceptance, setup, wiring-test and unit check commands
/// - Lane assignments that conflict with unit facts or lack a reason above the floor
/// - Declared skills the skill index cannot load
///
/// `regenerated` is the plan's `loom.regenerated` list.
pub fn validate_structural_preflight_with(
    stages: &[StageDefinition],
    repo_root: Option<&Path>,
    regenerated: &[RegeneratedPath],
) -> Vec<String> {
    let mut warnings = Vec::new();
    let docs = lint_docs_root(repo_root, &mut warnings);

    for stage in stages {
        preflight_stage::push_stage_warnings_in_plan(
            stage,
            stages,
            &docs,
            repo_root,
            &mut warnings,
        );
    }

    // Cross-stage wiring coverage: warn when artifact coverage is absent across the DAG.
    // This is the DAG-wide check; per-stage coherence is subsumed here to avoid
    // duplicate warnings.
    warnings.extend(check_cross_stage_wiring_coverage(stages));
    warnings.extend(check_file_ownership(stages, regenerated));
    warnings.extend(v2_units_warn::lane_fact_warnings(stages));
    warnings.extend(check_declared_skills(stages).warnings);

    if let Some(root) = repo_root.filter(|r| !r.as_os_str().is_empty()) {
        for stage in stages {
            preflight_commands::warn_repo_paths(stage, root, &mut warnings);
        }
    }

    warnings
}
