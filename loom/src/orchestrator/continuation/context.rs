//! Context preparation for stage continuation.

use anyhow::{anyhow, bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use crate::fs::work_dir::WorkDir;
use crate::git::branch::branch_name_for_stage;
use crate::handoff::generator::find_continuation_handoff;
use crate::handoff::schema::{parse_handoff_document, HandoffV2};
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;

/// Context prepared for continuing a stage after handoff
#[derive(Debug)]
pub struct ContinuationContext {
    pub stage: Stage,
    pub handoff_path: Option<PathBuf>,
    pub worktree_path: PathBuf,
    pub branch: String,
}

/// Prepare context for continuing a stage
///
/// Loads the stage, finds the latest handoff if available, and verifies
/// the worktree exists. Returns all the context needed to continue work.
///
/// # Arguments
/// * `stage_id` - The ID of the stage to continue
/// * `work_dir` - The .loom/work directory path
///
/// # Returns
/// ContinuationContext with stage, handoff path, worktree path, and branch
pub fn prepare_continuation(stage_id: &str, work_dir: &Path) -> Result<ContinuationContext> {
    let stage = load_stage(work_dir, stage_id)?;
    let handoff_path = find_continuation_handoff(stage_id, stage.session.as_deref(), work_dir)?;
    let (worktree_path, branch) = resolve_worktree_info(&stage, work_dir)?;

    Ok(ContinuationContext {
        stage,
        handoff_path,
        worktree_path,
        branch,
    })
}

/// Load handoff content from a markdown file
///
/// # Arguments
/// * `handoff_path` - Path to the handoff markdown file
///
/// # Returns
/// The full markdown content of the handoff file
pub fn load_handoff_content(handoff_path: &Path) -> Result<String> {
    if !handoff_path.exists() {
        bail!("Handoff file does not exist: {}", handoff_path.display());
    }

    fs::read_to_string(handoff_path)
        .with_context(|| format!("Failed to read handoff file: {}", handoff_path.display()))
}

/// Load a handoff file, returning `None` if it is not version 2 YAML.
pub fn load_handoff_v2(handoff_path: &Path) -> Result<Option<HandoffV2>> {
    let content = load_handoff_content(handoff_path)?;
    Ok(parse_handoff_document(&content))
}

/// Load a stage from .loom/work/stages/
fn load_stage(work_dir: &Path, stage_id: &str) -> Result<Stage> {
    crate::verify::transitions::load_stage(stage_id, work_dir).with_context(|| {
        format!("Stage file not found for: {stage_id}. Run 'loom stage create' first.")
    })
}

/// The project root holding `work_dir`'s state directory.
///
/// `WorkDir::project_root` owns the hop count from the `.loom/work` state root.
/// A single `parent()` would resolve worktree paths under `<repo>/.loom`.
fn project_root_of(work_dir: &Path) -> Result<PathBuf> {
    WorkDir::new(work_dir)
        .ok()
        .and_then(|wd| wd.project_root().map(Path::to_path_buf))
        .ok_or_else(|| {
            anyhow!(
                "Cannot determine project root from work_dir: {}",
                work_dir.display()
            )
        })
}

/// Resolve worktree path and branch for a stage
fn resolve_worktree_info(stage: &Stage, work_dir: &Path) -> Result<(PathBuf, String)> {
    if let Some(worktree_id) = &stage.worktree {
        let path = load_worktree_path(work_dir, worktree_id)?;
        let branch = branch_name_for_stage(&stage.id);
        Ok((path, branch))
    } else {
        Ok((project_root_of(work_dir)?, "main".to_string()))
    }
}

/// Load worktree path from worktree ID
fn load_worktree_path(work_dir: &Path, worktree_id: &str) -> Result<PathBuf> {
    let project_root = project_root_of(work_dir)?;

    let worktree_path = Worktree::worktree_path(&project_root, worktree_id);

    if !worktree_path.exists() {
        bail!(
            "Worktree directory does not exist: {}. Create it with 'loom worktree create'.",
            worktree_path.display()
        );
    }

    Ok(worktree_path)
}
