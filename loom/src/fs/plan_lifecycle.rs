//! Plan file lifecycle management - renaming plan files based on execution state.
//!
//! This module handles:
//! - Adding `IN_PROGRESS-` prefix when execution starts
//! - Replacing `IN_PROGRESS-` with `DONE-` when all stages are merged
//! - Checking plan source paths in config.toml
//! - Checking if all stages are merged

use anyhow::{Context, Result};
use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};
use toml_edit::value;

use crate::fs::memory::archive_run_state;
use crate::fs::work_dir::{self, WorkDir};
use crate::parser::frontmatter::extract_frontmatter_field;
use crate::planning::findings;

pub(crate) mod commit;
use commit::commit_post_completion_changes;

// Filename prefix constants
pub const IN_PROGRESS_PREFIX: &str = "IN_PROGRESS-";
pub const DONE_PREFIX: &str = "DONE-";
/// An abandoned plan at `<plan home>/archive/RETIRED-PLAN-<slug>.md`, where the home is
/// `doc/plans` for a standalone plan or `doc/plans/<feature>` for a feature plan.
pub const RETIRED_PREFIX: &str = "RETIRED-";

// ===== Filename Operations =====

/// Add a prefix to the plan filename, preserving the directory
pub fn add_prefix_to_filename(path: &Path, prefix: &str) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new("."));
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("plan.md");

    parent.join(format!("{prefix}{filename}"))
}

/// Remove a prefix from the plan filename if present
pub fn remove_prefix_from_filename(path: &Path, prefix: &str) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new("."));
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("plan.md");

    if let Some(stripped) = filename.strip_prefix(prefix) {
        parent.join(stripped)
    } else {
        path.to_path_buf()
    }
}

/// Check if the filename has a specific prefix
pub fn has_prefix(path: &Path, prefix: &str) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.starts_with(prefix))
}

// ===== Config Operations =====

/// Get the plan source path from config.toml
///
/// This is a convenience wrapper around `crate::fs::get_source_path` that accepts
/// a `WorkDir` reference instead of a raw path.
pub fn get_plan_source_path(work_dir: &WorkDir) -> Result<Option<PathBuf>> {
    crate::fs::get_source_path(work_dir.root())
}

/// Update the plan source path in config.toml.
///
/// Goes through the centralized `fs::work_dir` API so comments and unknown
/// keys (other tables, sandbox snapshots, etc.) are preserved.
pub fn update_plan_source_path(work_dir: &WorkDir, new_path: &Path) -> Result<()> {
    let mut doc = work_dir::read_config(work_dir.root())?;

    let plan = doc.entry("plan").or_insert(toml_edit::table());
    if let Some(table) = plan.as_table_mut() {
        table["source_path"] = value(new_path.display().to_string());
    }

    work_dir::write_config(work_dir.root(), &doc)
        .context("Failed to write .loom/work/config.toml")?;
    Ok(())
}

// ===== Merge Status =====

/// Check if all stages are merged by reading stage files.
pub fn all_stages_merged(work_dir: &WorkDir) -> Result<bool> {
    let stages_dir = work_dir.root().join("stages");

    if !stages_dir.exists() {
        return Ok(false);
    }

    let entries = fs::read_dir(&stages_dir).context("Failed to read stages directory")?;

    let mut found_any_stage = false;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }

        found_any_stage = true;

        let content = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read stage file: {}", path.display()))?;

        // Parse YAML frontmatter to check merged status
        match extract_frontmatter_field(&content, "merged") {
            Ok(Some(value)) if value == "true" => {
                // Stage is merged, continue checking others
            }
            _ => {
                // Not merged or error parsing
                return Ok(false);
            }
        }
    }

    // Must have at least one stage to be considered "all merged"
    Ok(found_any_stage)
}

// ===== Plan Lifecycle Functions =====

/// Mark the plan file as in-progress by adding `IN_PROGRESS-` prefix.
///
/// This is called when `loom run` starts execution.
/// If the plan already has `IN_PROGRESS-` prefix, this is a no-op.
/// If the plan has `DONE-` prefix, we skip (user re-running a completed plan).
///
/// Returns the new path if renamed, None if no rename was needed.
pub fn mark_plan_in_progress(work_dir: &WorkDir) -> Result<Option<PathBuf>> {
    let Some(current_path) = get_plan_source_path(work_dir)? else {
        return Ok(None);
    };
    let root = work_dir
        .project_root()
        .context("Cannot determine project root")?;

    // Already marked as in-progress
    if has_prefix(&current_path, IN_PROGRESS_PREFIX) {
        return Ok(None);
    }

    // Already done - user is re-running, leave as-is
    if has_prefix(&current_path, DONE_PREFIX) {
        println!(
            "  {} Plan already marked as DONE, skipping prefix update",
            "→".dimmed()
        );
        return Ok(None);
    }

    // Check file exists before renaming
    if !root.join(&current_path).exists() {
        return Ok(None);
    }

    let new_path = add_prefix_to_filename(&current_path, IN_PROGRESS_PREFIX);

    // Rename the file
    fs::rename(root.join(&current_path), root.join(&new_path)).with_context(|| {
        format!(
            "Failed to rename plan file from {} to {}",
            current_path.display(),
            new_path.display()
        )
    })?;

    // Update config.toml with new path
    update_plan_source_path(work_dir, &new_path)?;

    println!(
        "  {} Plan marked as in-progress: {}",
        "→".cyan().bold(),
        new_path.file_name().unwrap_or_default().to_string_lossy()
    );

    Ok(Some(new_path))
}

/// Mark the plan file as done by replacing `IN_PROGRESS-` with `DONE-` prefix.
///
/// This is called after the orchestrator completes successfully.
/// Generates the final review before renaming, once all stages are merged.
/// Repeated calls regenerate the review for an already-DONE plan. Review errors
/// and archive errors propagate and leave an in-progress plan available for retry.
///
/// Returns the new path if renamed, None if no rename was needed.
pub fn mark_plan_done_if_all_merged(work_dir: &WorkDir) -> Result<Option<PathBuf>> {
    let Some(current_path) = get_plan_source_path(work_dir)? else {
        return Ok(None);
    };
    let already_done = has_prefix(&current_path, DONE_PREFIX);
    if !already_done && !has_prefix(&current_path, IN_PROGRESS_PREFIX) {
        return Ok(None);
    }
    if !all_stages_merged(work_dir)? {
        return Ok(None);
    }

    // Use the plan's project, never the daemon's or caller's ambient checkout; a relative
    // `source_path` is relative to it, whatever the working directory is.
    let root = work_dir
        .main_project_root()
        .context("Cannot determine plan project root")?;
    if !root.join(&current_path).exists() {
        return Ok(None);
    }
    // Rebuild from final memories before archiving/renaming. Failure keeps IN_PROGRESS retryable.
    let review = crate::fs::plan_review::generate(work_dir.root(), &root, &root, false)
        .context("Failed to generate final plan review")?;
    import_review_findings(&root, &current_path, &review)?;
    if already_done {
        return Ok(None);
    }

    let without_prefix = remove_prefix_from_filename(&current_path, IN_PROGRESS_PREFIX);
    let new_path = add_prefix_to_filename(&without_prefix, DONE_PREFIX);
    archive_run_state_before_done(work_dir, &root)?;
    rename_completed_plan(work_dir, &root, &current_path, &new_path)?;
    Ok(Some(new_path))
}

/// Record the run review's open findings and questions in the plan's feature ledger. The import
/// is idempotent, so the repeated calls for an already-DONE plan add nothing; a failure leaves an
/// in-progress plan retryable. A plan outside the project root cannot sit in a feature's plan
/// home, so it has nothing to import; that case warns.
fn import_review_findings(root: &Path, plan: &Path, review: &Path) -> Result<()> {
    let plan_rel = match plan.strip_prefix(root) {
        Ok(relative) => relative,
        Err(_) if plan.is_relative() => plan,
        Err(_) => {
            eprintln!(
                "  {} Warning: plan {} is outside the project root; its review findings were not imported",
                "⚠".yellow().bold(),
                plan.display()
            );
            return Ok(());
        }
    };
    let text = fs::read_to_string(review)
        .with_context(|| format!("Failed to read run review {}", review.display()))?;
    findings::import_run_review(
        root,
        plan_rel,
        review.strip_prefix(root).unwrap_or(review),
        &text,
    )
    .context("Failed to import run review findings")?;
    Ok(())
}

fn rename_completed_plan(
    work_dir: &WorkDir,
    root: &Path,
    current_path: &Path,
    new_path: &Path,
) -> Result<()> {
    let (current_abs, new_abs) = (root.join(current_path), root.join(new_path));
    match fs::symlink_metadata(&new_abs) {
        Ok(_) => anyhow::bail!(
            "refusing to overwrite completed plan {}",
            new_path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("checking {}", new_path.display()))
        }
    }
    fs::rename(&current_abs, &new_abs).with_context(|| {
        format!(
            "Failed to rename plan file from {} to {}",
            current_path.display(),
            new_path.display()
        )
    })?;
    if let Err(error) = update_plan_source_path(work_dir, new_path) {
        return match fs::rename(&new_abs, &current_abs) {
            Ok(()) => Err(error.context("Plan rename rolled back after config update failed")),
            Err(rollback) => Err(error.context(format!(
                "Plan moved to {} but rollback failed: {rollback}; repair the configured source path before retrying",
                new_path.display()
            ))),
        };
    }
    println!(
        "  {} Plan marked as done: {}",
        "✓".green().bold(),
        new_path.file_name().unwrap_or_default().to_string_lossy()
    );
    if let Err(e) = commit_post_completion_changes(work_dir, current_path, new_path) {
        eprintln!(
            "  {} Warning: Failed to commit post-completion changes: {e}",
            "⚠".yellow().bold()
        );
    }
    Ok(())
}

/// Archive the run's state before the DONE rename. A journal that cannot be
/// archived is an error, which leaves the plan `IN_PROGRESS` for a retry.
fn archive_run_state_before_done(work_dir: &WorkDir, main_root: &Path) -> Result<()> {
    let plan_id = work_dir
        .load_config()
        .ok()
        .flatten()
        .and_then(|config| config.plan_id().map(str::to_owned));
    archive_run_state(work_dir.root(), main_root, plan_id.as_deref())?;
    Ok(())
}

#[cfg(test)]
#[path = "plan_lifecycle_tests.rs"]
mod tests;

#[cfg(test)]
mod import_tests;

#[cfg(test)]
mod relative_root_tests;
