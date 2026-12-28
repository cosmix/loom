use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::build_index;
use crate::skills::CATALOG_DIR_NAME;

/// Build the index of the client rooted at `root`, whose skills, catalog and
/// hooks are `skills/`, `loom-skill-catalog/` and `hooks/loom/` under it.
pub fn execute_in_agent_dir(root: &Path, verbose: bool) -> Result<()> {
    let skills_dir = root.join("skills");
    let catalog_dir = crate::skills::catalog_dir_for(&skills_dir);
    write_index(&skills_dir, &catalog_dir, &root.join("hooks/loom"), verbose)
}

/// Build agy's index. Its skills and hooks are under `<gemini_dir>/config`,
/// its catalog beside them in `<gemini_dir>` itself.
pub fn execute_for_agy(gemini_dir: &Path, verbose: bool) -> Result<()> {
    write_index(
        &gemini_dir.join("config/skills"),
        &gemini_dir.join(CATALOG_DIR_NAME),
        &crate::fs::permissions::agy_hooks_dir(gemini_dir),
        verbose,
    )
}

/// Write the index of `skills_dir` and `catalog_dir` into `output_dir`; nothing
/// when neither exists.
fn write_index(
    skills_dir: &Path,
    catalog_dir: &Path,
    output_dir: &Path,
    verbose: bool,
) -> Result<()> {
    if !skills_dir.is_dir() && !catalog_dir.is_dir() {
        return Ok(());
    }
    let (index, count) = build_index(&[skills_dir, catalog_dir])?;
    let output_file = output_dir.join("skill-keywords.json");
    fs::create_dir_all(output_dir)
        .with_context(|| format!("Failed to create {}", output_dir.display()))?;
    let json = serde_json::to_string_pretty(&index)?;
    fs::write(&output_file, json)
        .with_context(|| format!("Failed to write {}", output_file.display()))?;
    if verbose {
        println!(
            "Built {} skill keywords from {count} skills in {}",
            index.len(),
            skills_dir.display()
        );
    }
    Ok(())
}
