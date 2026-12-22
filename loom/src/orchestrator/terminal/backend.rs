//! Shared tmux availability checks and merge resolver worktree lookup.

use anyhow::Result;
use std::path::Path;

use crate::git::branch::branch_name_for_stage;
use crate::git::worktree::real_worktree_path;
use crate::models::worktree::Worktree;

/// Why a session cannot start without `tmux` on PATH: the `loom run`
/// preflight, `loom init` and the spawn dispatcher all report it.
pub const TMUX_MISSING_MESSAGE: &str =
    "Loom needs tmux on PATH to start sessions. Install tmux and retry.";

/// Fail with [`TMUX_MISSING_MESSAGE`] when `tmux_available` reports no tmux.
pub fn require_tmux(tmux_available: impl Fn() -> bool) -> Result<()> {
    if tmux_available() {
        Ok(())
    } else {
        Err(anyhow::anyhow!(TMUX_MISSING_MESSAGE))
    }
}

/// The stage worktree a merge resolver works in. Errors when its directory
/// is missing or not a real one: the caller routes the stage to human review.
pub fn merge_resolver_worktree(repo_root: &Path, stage_id: &str) -> Result<Worktree> {
    let path = real_worktree_path(stage_id, repo_root)?;
    if !path.is_dir() {
        anyhow::bail!(
            "the stage worktree {} is missing; the merge resolver works there",
            path.display()
        );
    }
    Ok(Worktree::new(
        stage_id.to_string(),
        path,
        branch_name_for_stage(stage_id),
    ))
}

/// Whether `tmux` is on PATH. Every session loom starts runs in tmux, so the
/// run entry points and `loom init <plan>` all probe it through this one fn.
pub fn tmux_on_path() -> bool {
    which::which("tmux").is_ok()
}
