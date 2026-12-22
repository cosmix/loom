//! Validate plan text and collect structured findings.

use std::path::{Path, PathBuf};

mod checks;
mod claims;
#[cfg(test)]
mod claims_tests;
mod inputs;
pub mod report;
#[cfg(test)]
mod report_tests;

/// Walk up from plan_path.parent() looking for a directory containing `.git`.
/// Handles both `.git` directories and `.git` files (worktrees).
pub(crate) fn find_repo_root(plan_path: &Path) -> Option<PathBuf> {
    plan_path
        .parent()?
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}
