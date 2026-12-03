//! Plan document parser - extracts YAML metadata from markdown files

use anyhow::{Context, Result};
use std::path::Path;

mod extraction;
mod fence;
#[cfg(test)]
mod fence_contract_tests;
mod validation;

// Re-export functions for internal use
pub use extraction::{
    extract_plan_name, extract_yaml_metadata, extract_yaml_metadata_with_ranges, ExtractedMetadata,
};
pub(crate) use fence::{closing_run, fence_len_for};
pub use validation::{parse_and_validate, parse_error_text, parse_metadata};

/// Result of parsing a plan document
#[derive(Debug)]
pub struct ParsedPlan {
    pub id: String,
    pub name: String,
    pub source_path: String,
    pub stages: Vec<crate::plan::schema::StageDefinition>,
    /// Full metadata including sandbox config (for recommendations/validation)
    pub metadata: crate::plan::schema::LoomMetadata,
}

/// The schema-parsed `loom:` metadata of a plan's text, without validation.
pub fn parse_plan_metadata(content: &str) -> Result<crate::plan::schema::LoomMetadata> {
    parse_metadata(&extraction::extract_yaml_metadata(content)?)
}

/// Parse a plan document and extract loom metadata
pub fn parse_plan(path: &Path) -> Result<ParsedPlan> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read plan file: {}", path.display()))?;

    parse_plan_content(&content, path)
}

/// Parse plan content (for testing without file system)
pub fn parse_plan_content(content: &str, source_path: &Path) -> Result<ParsedPlan> {
    // Extract plan name from first H1 header
    let name = extraction::extract_plan_name(content)?;

    // Generate plan ID from filename
    let id = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    // Extract YAML metadata block
    let yaml_content = extraction::extract_yaml_metadata(content)?;

    // Parse and validate YAML
    let metadata = validation::parse_and_validate(&yaml_content)?;

    Ok(ParsedPlan {
        id,
        name,
        source_path: source_path.to_string_lossy().to_string(),
        stages: metadata.loom.stages.clone(),
        metadata,
    })
}

/// Load a stage definition by id from the active plan.
///
/// Resolves the active plan path from `work_dir` (the `.loom/work` directory), parses
/// it, and returns the matching [`StageDefinition`](crate::plan::schema::StageDefinition).
/// Returns `Ok(None)` when no plan source is configured or the stage id is not
/// present. This is the single canonical "read a stage back from the plan"
/// helper — callers that need only one field (e.g. `code_review`, `after_stage`)
/// project off the returned definition.
pub fn load_stage_definition_from_plan(
    stage_id: &str,
    work_dir: &Path,
) -> Result<Option<crate::plan::schema::StageDefinition>> {
    let plan_path = match crate::fs::resolve_source_path(work_dir)? {
        Some(path) => path,
        None => return Ok(None),
    };

    std::fs::read_to_string(&plan_path)
        .with_context(|| format!("Failed to read plan file: {}", plan_path.display()))
        .and_then(|content| stage_definition_in(&content, stage_id))
        .with_context(|| format!("Failed to parse plan: {}", plan_path.display()))
}

/// Find a stage by id in a plan's extracted and validated metadata.
pub fn stage_definition_in(
    content: &str,
    stage_id: &str,
) -> Result<Option<crate::plan::schema::StageDefinition>> {
    let yaml_content = extraction::extract_yaml_metadata(content)?;
    let metadata = parse_and_validate(&yaml_content)?;
    Ok(metadata.loom.stages.into_iter().find(|s| s.id == stage_id))
}

#[cfg(test)]
mod tests;
