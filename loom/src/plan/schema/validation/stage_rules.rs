//! Stage identity, dependencies, and ordering of local validation rules.

use std::collections::HashSet;

use crate::validation::validate_stage_id;

use super::super::types::{Implementer, StageDefinition, ValidationError};
use super::path_checks::has_parent_component;
use super::plan_rules::check_ceiling_minimum;
use super::sandbox_rules::validate_stage_sandbox_config;
use super::stage_content_rules::{
    push_artifact_errors, push_bug_fix_errors, push_regression_test_errors,
    push_truth_check_errors, push_wiring_errors,
};
use super::{acceptance_command, criterion_hazards};

pub(super) fn push_stage_errors(
    stage: &StageDefinition,
    stage_ids: &HashSet<&String>,
    errors: &mut Vec<ValidationError>,
) -> bool {
    if stage.id.is_empty() {
        errors.push(ValidationError {
            message: "Stage ID cannot be empty".to_string(),
            stage_id: None,
        });
        return false;
    }

    push_identity_errors(stage, errors);
    push_implementer_errors(stage, errors);
    push_working_dir_errors(stage, errors);
    push_dependency_errors(stage, stage_ids, errors);
    acceptance_command::push_acceptance_errors(stage, errors);
    criterion_hazards::push_hazard_errors(stage, errors);
    push_artifact_errors(stage, errors);
    push_wiring_errors(stage, errors);
    push_truth_check_errors("before_stage", &stage.before_stage, &stage.id, errors);
    push_truth_check_errors("after_stage", &stage.after_stage, &stage.id, errors);
    true
}

pub(super) fn push_late_stage_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    validate_stage_sandbox_config(&stage.sandbox, errors, &stage.id);
    push_bug_fix_errors(stage, errors);
    push_regression_test_errors(stage, errors);
    check_ceiling_minimum(
        "context_ceiling_tokens",
        stage.context_ceiling_tokens,
        Some(&stage.id),
        errors,
    );
}

fn push_identity_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    // Validate stage ID is safe for file paths (prevents path traversal attacks)
    if let Err(e) = validate_stage_id(&stage.id) {
        errors.push(ValidationError {
            message: format!("Invalid stage ID: {e}"),
            stage_id: Some(stage.id.clone()),
        });
    }

    // Check for empty name
    if stage.name.is_empty() {
        errors.push(ValidationError {
            message: "Stage name cannot be empty".to_string(),
            stage_id: Some(stage.id.clone()),
        });
    }
}

fn push_implementer_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    // `implementers: []` is not "the default" — it names zero lanes to
    // delegate to, which no stage can execute. Omitting the key is how a
    // plan asks for the default (`["claude"]`); an explicit empty list is
    // a mistake worth failing on rather than silently reinterpreting.
    if stage.implementers.is_empty() {
        errors.push(ValidationError {
            message: "implementers cannot be an empty list. Omit the key for the \
                      default [\"claude\"], or name the lanes this stage may use."
                .to_string(),
            stage_id: Some(stage.id.clone()),
        });
    }

    // Order is informational only and carries no routing meaning, so a
    // repeat is a likely typo rather than emphasis.
    let mut seen_lanes: Vec<Implementer> = Vec::new();
    for lane in &stage.implementers {
        if seen_lanes.contains(lane) {
            errors.push(ValidationError {
                message: format!(
                    "implementers lists '{lane}' more than once. Each lane may appear \
                     at most once; order is informational only."
                ),
                stage_id: Some(stage.id.clone()),
            });
        } else {
            seen_lanes.push(*lane);
        }
    }
}

fn push_working_dir_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    // Validate working_dir to prevent path traversal
    if has_parent_component(&stage.working_dir) {
        errors.push(ValidationError {
            message: "working_dir cannot contain path traversal (..)".to_string(),
            stage_id: Some(stage.id.clone()),
        });
    }
    if stage.working_dir.starts_with('/') {
        errors.push(ValidationError {
            message: "working_dir must be relative path".to_string(),
            stage_id: Some(stage.id.clone()),
        });
    }
}

fn push_dependency_errors(
    stage: &StageDefinition,
    stage_ids: &HashSet<&String>,
    errors: &mut Vec<ValidationError>,
) {
    // Validate dependencies exist and have valid IDs
    for dep in &stage.dependencies {
        // Validate dependency ID format (prevents path traversal in dependency refs)
        if let Err(e) = validate_stage_id(dep) {
            errors.push(ValidationError {
                message: format!("Invalid dependency ID '{dep}': {e}"),
                stage_id: Some(stage.id.clone()),
            });
            continue;
        }

        if !stage_ids.contains(dep) {
            errors.push(ValidationError {
                message: format!("Unknown dependency: '{dep}'"),
                stage_id: Some(stage.id.clone()),
            });
        }

        // Check for self-dependency
        if dep == &stage.id {
            errors.push(ValidationError {
                message: "Stage cannot depend on itself".to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
    }
}
