//! Artifact, wiring, truth check, and regression test validation.

use super::super::types::{StageDefinition, TruthCheck, ValidationError};
use super::path_checks::has_parent_component;

pub(super) fn push_artifact_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    if stage.artifacts.len() > 100 {
        errors.push(ValidationError {
            message: format!("Too many artifacts ({}, max 100)", stage.artifacts.len()),
            stage_id: Some(stage.id.clone()),
        });
    }
    for (idx, artifact) in stage.artifacts.iter().enumerate() {
        if has_parent_component(artifact) {
            errors.push(ValidationError {
                message: format!("Artifact #{} contains path traversal (..)", idx + 1),
                stage_id: Some(stage.id.clone()),
            });
        }
        if artifact.starts_with('/') {
            errors.push(ValidationError {
                message: format!("Artifact #{} must be relative path", idx + 1),
                stage_id: Some(stage.id.clone()),
            });
        }
    }
}

pub(super) fn push_wiring_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    for (idx, wiring) in stage.wiring.iter().enumerate() {
        // Validate source path
        if has_parent_component(&wiring.source) {
            errors.push(ValidationError {
                message: format!("Wiring #{} source contains path traversal (..)", idx + 1),
                stage_id: Some(stage.id.clone()),
            });
        }
        if wiring.source.starts_with('/') {
            errors.push(ValidationError {
                message: format!("Wiring #{} source must be relative path", idx + 1),
                stage_id: Some(stage.id.clone()),
            });
        }
        // Validate pattern length (DoS prevention)
        if wiring.pattern.len() > 500 {
            errors.push(ValidationError {
                message: format!("Wiring #{} pattern exceeds 500 character limit", idx + 1),
                stage_id: Some(stage.id.clone()),
            });
        }
        // Validate pattern is valid regex; a `literal` pattern is matched as written
        if let (false, Err(e)) = (wiring.literal, regex::Regex::new(&wiring.pattern)) {
            errors.push(ValidationError {
                message: format!("Wiring #{} has invalid regex pattern: {}", idx + 1, e),
                stage_id: Some(stage.id.clone()),
            });
        }
        // Validate description not empty
        if wiring.description.trim().is_empty() {
            errors.push(ValidationError {
                message: format!("Wiring #{} description cannot be empty", idx + 1),
                stage_id: Some(stage.id.clone()),
            });
        }
    }
}

/// Validate a stage's `before_stage` or `after_stage` truth checks (`field`
/// names which): at most 20, each command non-empty and at most 500 characters.
pub(super) fn push_truth_check_errors(
    field: &str,
    checks: &[TruthCheck],
    stage_id: &str,
    errors: &mut Vec<ValidationError>,
) {
    let stage_id = Some(stage_id.to_string());
    if checks.len() > 20 {
        errors.push(ValidationError {
            message: format!("Too many {field} checks ({}, max 20)", checks.len()),
            stage_id: stage_id.clone(),
        });
    }
    for (idx, check) in checks.iter().enumerate() {
        if check.command.trim().is_empty() {
            errors.push(ValidationError {
                message: format!("{field} check #{} command cannot be empty", idx + 1),
                stage_id: stage_id.clone(),
            });
        }
        if check.command.len() > 500 {
            errors.push(ValidationError {
                message: format!(
                    "{field} check #{} command too long ({} chars, max 500)",
                    idx + 1,
                    check.command.len()
                ),
                stage_id: stage_id.clone(),
            });
        }
    }
}

pub(super) fn push_bug_fix_errors(stage: &StageDefinition, errors: &mut Vec<ValidationError>) {
    if stage.bug_fix == Some(true) && stage.regression_test.is_none() {
        errors.push(ValidationError {
            message: "bug_fix stages must define a regression_test with file path and patterns"
                .to_string(),
            stage_id: Some(stage.id.clone()),
        });
    }
}

pub(super) fn push_regression_test_errors(
    stage: &StageDefinition,
    errors: &mut Vec<ValidationError>,
) {
    if let Some(ref rt) = stage.regression_test {
        // Validate file path
        if rt.file.trim().is_empty() {
            errors.push(ValidationError {
                message: "regression_test.file cannot be empty".to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
        if has_parent_component(&rt.file) {
            errors.push(ValidationError {
                message: "regression_test.file cannot contain path traversal (..)".to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
        if rt.file.starts_with('/') {
            errors.push(ValidationError {
                message: "regression_test.file must be relative path".to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
        // Validate must_contain has entries
        if rt.must_contain.is_empty() {
            errors.push(ValidationError {
                message: "regression_test.must_contain must have at least one pattern".to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
        // Warn: regression_test without bug_fix flag
        if stage.bug_fix != Some(true) {
            // This is a warning-level issue, but we include it as an error
            // to enforce consistency (regression tests should accompany bug_fix flag)
            errors.push(ValidationError {
                message: "regression_test defined but bug_fix is not true — regression tests should accompany bug_fix: true"
                    .to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
    }
}
