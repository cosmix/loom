//! Git branch management operations
//!
//! This module provides branch operations organized by concern:
//!
//! - `info`: BranchInfo type and parsing
//! - `operations`: Core CRUD operations (create, delete, list)
//! - `status`: Working tree status checking
//! - `ancestry`: Branch ancestry and merge detection
//! - `cleanup`: Branch cleanup after merges
//! - `naming`: Loom branch naming conventions

mod ancestry;
mod cleanup;
mod info;
mod naming;
mod operations;
mod status;
mod unmerged;

pub(crate) use operations::{
    checked_out_branch_with, current_branch_with, resolve_target_branch_with,
};
pub(crate) use status::pinned_uncommitted_changes;
pub(crate) use unmerged::{unmerged_loom_branches, UnmergedBranches};

// Re-export all public items
pub use ancestry::{
    commits_ahead_of, commits_between, get_branch_head, is_ancestor_of, is_branch_merged,
};
pub use cleanup::cleanup_merged_branches;
pub use info::BranchInfo;
pub use naming::{branch_name_for_stage, branch_ref, stage_id_from_branch};
pub use operations::{
    branch_exists, create_branch, current_branch, default_branch, delete_branch, list_branches,
    list_loom_branches, resolve_target_branch,
};
pub use status::{
    get_uncommitted_changes_summary, has_uncommitted_changes, list_working_tree_changes,
};
