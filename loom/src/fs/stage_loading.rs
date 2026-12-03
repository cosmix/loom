//! Shared utilities for loading stage definitions from .loom/work/stages/ files.
//!
//! Stage file frontmatter includes runtime-only keys such as `status` and
//! `worktree`. We parse it as a [`Stage`] before projecting it to
//! [`StageDefinition`], whose `deny_unknown_fields` catches typos in plan YAML.
//! Both conversion directions use `copy_shared_stage_fields` to preserve the
//! fields common to the two types.

use anyhow::{Context, Result};
use std::path::Path;

use crate::fs::locking::MAX_LOCKED_FILE_BYTES;
use crate::fs::safe_read::read_to_string_no_follow;
use crate::models::stage::shared_fields::copy_shared_stage_fields;
use crate::models::stage::Stage;
use crate::parser::frontmatter::parse_from_markdown;
use crate::plan::schema::StageDefinition;
use crate::validation::validate_id;

/// Deserialize a [`StageDefinition`] from a stage markdown file's YAML
/// frontmatter.
///
/// Stage files hold a full serialized [`Stage`], not a `StageDefinition`, so
/// the frontmatter is parsed as a `Stage` first and then projected down via
/// `definition_from_stage`.
pub fn extract_stage_definition(content: &str) -> Result<StageDefinition> {
    let stage: Stage = parse_from_markdown(content, "Stage")?;
    Ok(definition_from_stage(&stage))
}

/// Project a runtime [`Stage`] down to the plan-level fields
/// [`StageDefinition`] carries.
fn definition_from_stage(stage: &Stage) -> StageDefinition {
    let mut definition = StageDefinition::default();
    copy_shared_stage_fields!(stage => definition);
    // `Stage::working_dir` is `Option<String>` (unset means "not yet
    // resolved"); `StageDefinition::working_dir` is a required `String`
    // that defaults to the worktree root when the plan omitted it.
    definition.working_dir = stage.working_dir.clone().unwrap_or_else(|| ".".to_string());
    // `Stage::stage_type` is resolved (non-optional) by `detect_stage_type`
    // at `from_definition` time; wrap it back into the plan's `Option` so it
    // reads as the plan author's explicit, final answer.
    definition.stage_type = Some(stage.stage_type);
    definition
}

/// Load stage definitions from .loom/work/stages/ directory
pub fn load_stages_from_work_dir(stages_dir: &Path) -> Result<Vec<StageDefinition>> {
    let mut stages = Vec::new();

    for entry in std::fs::read_dir(stages_dir)
        .with_context(|| format!("Failed to read stages directory: {}", stages_dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();

        // Skip non-markdown files
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }

        // Read and parse the stage file
        let content = read_to_string_no_follow(&path, MAX_LOCKED_FILE_BYTES)
            .with_context(|| format!("Failed to read stage file: {}", path.display()))?;

        // Parse the file's full Stage frontmatter and project it down to a
        // StageDefinition (lossless for every field StageDefinition carries —
        // stage_type, auto_merge, sandbox, context_ceiling_tokens, plan_overview,
        // before/after_stage
        // all survive).
        let stage_def = extract_stage_definition(&content)
            .with_context(|| format!("Could not parse stage record {}", path.display()))?;
        validate_id(&stage_def.id)
            .with_context(|| format!("Invalid stage ID in {}", path.display()))?;
        anyhow::ensure!(
            !stages
                .iter()
                .any(|existing: &StageDefinition| existing.id == stage_def.id),
            "Duplicate persisted stage ID: {}",
            stage_def.id
        );

        stages.push(stage_def);
    }

    Ok(stages)
}

#[cfg(test)]
#[path = "tests_stage_loading.rs"]
mod tests;

#[cfg(test)]
#[path = "tests_stage_loading_fields.rs"]
mod tests_fields;

#[cfg(test)]
#[path = "tests_stage_loading_round_trip.rs"]
mod tests_round_trip;
