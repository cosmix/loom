//! Tests for worktree and branch cleanup.

use super::*;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn test_clean_worktrees_when_no_directory() {
    let temp_dir = TempDir::new().unwrap();

    // Initialize as a git repo so git commands don't fail
    Command::new("git")
        .args(["init"])
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    let result = clean_worktrees(temp_dir.path());
    assert!(result.is_ok());
    // Returns (0, 0) when no .worktrees directory exists
    assert_eq!(result.unwrap(), (0, 0));
}

#[test]
fn an_empty_worktrees_file_is_removed_and_counts_as_no_directory() {
    let repo = crate::test_git::TestRepo::builder().create();
    let worktrees = repo.path().join(".worktrees");
    std::fs::write(&worktrees, "").unwrap();

    assert_eq!(clean_worktrees(repo.path()).unwrap(), (0, 0));
    assert!(worktrees.symlink_metadata().is_err());
}

#[test]
fn failed_branch_listing_never_authorizes_cleanup() {
    for branches in [Vec::new(), vec![("loom/unfinished".into(), 2)]] {
        let listing = UnmergedBranches {
            target_branch: "main".into(),
            branches,
            listing_error: Some("git branch --list failed".into()),
        };
        let error = confirm_branch_deletion_listing(listing, Vec::new()).unwrap_err();
        assert!(error.to_string().contains("cannot inspect loom branches"));
    }
}

#[test]
fn successful_empty_branch_listing_authorizes_cleanup() {
    let listing = UnmergedBranches {
        target_branch: "main".into(),
        branches: Vec::new(),
        listing_error: None,
    };
    assert!(confirm_branch_deletion_listing(listing, Vec::new()).unwrap());
}
