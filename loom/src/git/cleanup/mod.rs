//! Cleanup utilities for successful merge operations
//!
//! This module provides reusable functions for cleaning up resources after
//! a successful merge. It consolidates cleanup logic that was previously
//! duplicated across multiple commands (verify, stage complete, clean).
//!
//! ## Cleanup Phases
//!
//! A successful merge cleanup involves several phases:
//! 1. Worktree removal - Remove the isolated git worktree
//! 2. Branch deletion - Delete the loom/{stage-id} branch
//! 3. Global Git pruning - Only during explicitly forced cleanup
//!
//! ## Usage
//!
//! ```rust,ignore
//! use loom::git::cleanup::{CleanupConfig, cleanup_after_merge};
//!
//! let config = CleanupConfig::default();
//! cleanup_after_merge("stage-1", repo_root, &config)?;
//! ```

mod batch;
mod branch;
mod config;
mod removal;
pub(crate) mod worktree;
mod worktree_failure;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cleanup_ownership;
#[cfg(test)]
mod tests_spool;
#[cfg(test)]
mod tests_stage_cache;
#[cfg(test)]
mod tests_tracked_scaffold;

// Re-export public API
pub use batch::{cleanup_after_merge, cleanup_multiple_stages, needs_cleanup, prune_worktrees};
pub use branch::cleanup_branch;
// Fail-closed existence probe: unlike `git::branch::branch_exists` it surfaces
// git failures instead of collapsing them to "absent". Crate-visible so the
// merge lifecycle can refuse cleanup on an unanswerable query.
pub(crate) use branch::branch_exists_strict;
pub use config::{CleanupConfig, CleanupResult};
pub(crate) use removal::require_stage_contained;
pub use removal::{
    cleanup_destructive_stage, cleanup_verified_stage, destructive_removal_confirmation,
    stage_resources_exist,
};
pub use worktree::cleanup_worktree;
