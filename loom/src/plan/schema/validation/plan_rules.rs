//! Plan-level schema rules and context ceiling limits.

use std::collections::HashSet;

use crate::models::constants::MIN_CONTEXT_CEILING_TOKENS;

use super::super::types::{LoomConfig, LoomMetadata, ValidationError};
use super::sandbox_rules::validate_sandbox_config;
use super::v2_fields;

pub(super) fn push_plan_errors(
    metadata: &LoomMetadata,
    stage_ids: &HashSet<&String>,
    errors: &mut Vec<ValidationError>,
) {
    // Check version
    if !matches!(metadata.loom.version, 1 | 2) {
        errors.push(ValidationError {
            message: format!(
                "Unsupported version: {}. Supported versions: 1, 2.",
                metadata.loom.version
            ),
            stage_id: None,
        });
    }
    v2_fields::push_v2_field_errors(metadata, errors);

    // Validate plan-level sandbox configuration
    validate_sandbox_config(&metadata.loom.sandbox, errors);

    check_plan_ceiling_minimums(&metadata.loom, errors);

    // Check for empty stages
    if metadata.loom.stages.is_empty() {
        errors.push(ValidationError {
            message: "No stages defined".to_string(),
            stage_id: None,
        });
    }

    // Check for duplicate stage IDs
    if stage_ids.len() != metadata.loom.stages.len() {
        errors.push(ValidationError {
            message: "Duplicate stage IDs detected".to_string(),
            stage_id: None,
        });
    }
}

/// The floor every context ceiling must clear, whichever field carries it.
///
/// Below [`MIN_CONTEXT_CEILING_TOKENS`] a session cannot hold its own signal
/// plus a turn of work: the hook's 100% branch fires on the first tool call,
/// the daemon backstop kills the successor just as fast, and the plan makes no
/// progress at all. That is an ERROR rather than a warning — a run that cannot
/// advance must not start.
///
/// `stage_id` names the stage when the ceiling is a stage's own, and is `None`
/// for the plan-level fields of [`crate::plan::schema::types::LoomConfig`].
pub(super) fn check_ceiling_minimum(
    field: &str,
    ceiling: Option<u32>,
    stage_id: Option<&str>,
    errors: &mut Vec<ValidationError>,
) {
    let Some(ceiling) = ceiling else {
        return;
    };
    if ceiling >= MIN_CONTEXT_CEILING_TOKENS {
        return;
    }

    let scope = match stage_id {
        Some(id) => format!("Stage '{id}': "),
        None => "Plan-level ".to_string(),
    };
    errors.push(ValidationError {
        message: format!(
            "{scope}{field} must be at least {MIN_CONTEXT_CEILING_TOKENS} tokens (got {ceiling})"
        ),
        stage_id: stage_id.map(str::to_string),
    });
}

/// The plan-level ceilings ([`LoomConfig::context_ceiling_tokens`] and
/// [`LoomConfig::subagent_ceiling_tokens`]) get the same floor a stage's own
/// ceiling gets: `commands/init/plan_setup.rs` persists them verbatim to
/// `.loom/work/config.toml`, where they become the default for every stage that
/// sets none, and the hook and the daemon backstop both read them from there.
fn check_plan_ceiling_minimums(config: &LoomConfig, errors: &mut Vec<ValidationError>) {
    check_ceiling_minimum(
        "context_ceiling_tokens",
        config.context_ceiling_tokens,
        None,
        errors,
    );
    check_ceiling_minimum(
        "subagent_ceiling_tokens",
        config.subagent_ceiling_tokens,
        None,
        errors,
    );
}
