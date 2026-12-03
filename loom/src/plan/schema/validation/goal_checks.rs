//! Goal verification requirements for standard and integration-verify stages.

use super::super::detect::detect_stage_type;
use super::super::types::{StageDefinition, StageType, ValidationError};
use super::wiring_warnings::any_integration_verify_stage_wires;

pub(super) fn push_goal_check_errors(
    stage: &StageDefinition,
    all_stages: &[StageDefinition],
    errors: &mut Vec<ValidationError>,
) {
    let resolved_type = detect_stage_type(stage);
    if matches!(
        resolved_type,
        StageType::Standard | StageType::IntegrationVerify
    ) {
        push_goal_backward_errors(stage, resolved_type, errors);
        push_leaf_stage_errors(stage, resolved_type, all_stages, errors);
    }
}

fn push_goal_backward_errors(
    stage: &StageDefinition,
    resolved_type: StageType,
    errors: &mut Vec<ValidationError>,
) {
    // Standard and IntegrationVerify stages must define either:
    // 1. Non-empty acceptance criteria, OR
    // 2. At least one goal-backward check (artifacts, wiring, wiring_tests, dead_code_check)
    let has_acceptance = !stage.acceptance.is_empty();
    let has_goal_checks = stage.has_any_goal_checks();

    if !has_acceptance && !has_goal_checks {
        let stage_type_desc = match resolved_type {
            StageType::IntegrationVerify => "IntegrationVerify",
            _ => "Standard",
        };
        errors.push(ValidationError {
            message: format!(
                "{} stages must define acceptance criteria or at least one artifact, wiring check, or wiring_test. \
                 These define observable outcomes that verify the stage actually works.",
                stage_type_desc
            ),
            stage_id: Some(stage.id.clone()),
        });
    }
}

fn push_leaf_stage_errors(
    stage: &StageDefinition,
    resolved_type: StageType,
    all_stages: &[StageDefinition],
    errors: &mut Vec<ValidationError>,
) {
    // Leaf stage error: Standard stage with artifacts but no wiring verification
    // is risky when it is a leaf because nothing downstream can catch missing wiring.
    if matches!(resolved_type, StageType::Standard)
        && !stage.artifacts.is_empty()
        && stage.consumer_deferred.is_none()
        && !stage.has_wiring_coverage()
    {
        // A stage is a leaf if no other stage lists it in its dependencies.
        let is_leaf = !all_stages
            .iter()
            .any(|other| other.id != stage.id && other.dependencies.contains(&stage.id));

        if is_leaf && !any_integration_verify_stage_wires(all_stages) {
            errors.push(ValidationError {
                message: "Standard leaf stage has artifacts but no wiring, wiring_tests, reachable or consumer_deferred. \
                          Add wiring checks to verify the artifacts are integrated, \
                          add a downstream stage that verifies integration, or declare `consumer_deferred`."
                    .to_string(),
                stage_id: Some(stage.id.clone()),
            });
        }
    }
}
