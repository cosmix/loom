//! Tests for scaffold/cleanup handling of `.loom/memory-spool.jsonl`.
//!
//! Regression coverage for the bug where a stage that recorded a memory note
//! left a drained `.loom/memory-spool.jsonl` on disk, which made non-forced
//! `git worktree remove` refuse the worktree (untracked, and previously
//! nothing removed or ignored it).

use super::tests::{git_ok, setup_git_repo};
use crate::git::cleanup::cleanup_worktree;
use crate::git::cleanup::worktree::remove_worktree_scaffold_with_known_paths as remove_worktree_scaffold;
use serial_test::serial;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_remove_worktree_scaffold_removes_drained_spool() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_path = temp_dir.path().join("worktree");
    let loom_dir = worktree_path.join(".loom");
    fs::create_dir_all(&loom_dir).unwrap();
    fs::write(loom_dir.join("memory-spool.jsonl"), "").unwrap();

    let result = remove_worktree_scaffold(&worktree_path);
    assert!(result.is_ok());
    assert!(!loom_dir.join("memory-spool.jsonl").exists());
    assert!(!loom_dir.exists(), "empty .loom dir should be removed too");
}

#[test]
fn test_remove_worktree_scaffold_preserves_non_spool_loom_content() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_path = temp_dir.path().join("worktree");
    let loom_dir = worktree_path.join(".loom");
    fs::create_dir_all(&loom_dir).unwrap();
    fs::write(loom_dir.join("memory-spool.jsonl"), "").unwrap();
    fs::write(loom_dir.join("config.toml"), "key = 1").unwrap();

    let result = remove_worktree_scaffold(&worktree_path);
    assert!(result.is_ok());
    assert!(
        !loom_dir.join("memory-spool.jsonl").exists(),
        "drained spool should still be removed"
    );
    assert!(
        loom_dir.join("config.toml").exists(),
        ".loom holding non-spool content should survive"
    );
    assert!(loom_dir.exists(), "non-empty .loom dir should be kept");
}

#[cfg(unix)]
#[test]
fn test_remove_worktree_scaffold_does_not_follow_spool_symlink() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_path = temp_dir.path().join("worktree");
    let loom_dir = worktree_path.join(".loom");
    fs::create_dir_all(&loom_dir).unwrap();
    let outside_target = temp_dir.path().join("outside.jsonl");
    fs::write(&outside_target, "keep").unwrap();
    std::os::unix::fs::symlink(&outside_target, loom_dir.join("memory-spool.jsonl")).unwrap();

    let result = remove_worktree_scaffold(&worktree_path);
    assert!(result.is_ok());
    assert!(
        fs::symlink_metadata(loom_dir.join("memory-spool.jsonl")).is_ok(),
        "a symlink at the spool path must never be followed or removed"
    );
    assert!(outside_target.exists(), "symlink target must be untouched");
}

#[test]
#[serial]
fn test_cleanup_worktree_succeeds_with_drained_spool_present() {
    // Regression test for the real failure this fixes: a stage that recorded
    // a memory note leaves `.loom/memory-spool.jsonl` on disk after the
    // daemon drains it, which made non-forced `git worktree remove` refuse
    // (untracked, and previously nothing removed or ignored it). This must
    // fail against the pre-fix code.
    let temp_dir = setup_git_repo();

    let worktrees_dir = temp_dir.path().join(".worktrees");
    fs::create_dir_all(&worktrees_dir).unwrap();
    git_ok(
        temp_dir.path(),
        &[
            "worktree",
            "add",
            ".worktrees/stage-1",
            "-b",
            "loom/stage-1",
        ],
    );

    let loom_dir = worktrees_dir.join("stage-1").join(".loom");
    fs::create_dir_all(&loom_dir).unwrap();
    fs::write(loom_dir.join("memory-spool.jsonl"), "{}\n").unwrap();
    let work_dir = temp_dir.path().join(".loom/work");
    fs::create_dir_all(&work_dir).unwrap();
    crate::git::worktree::capture_main_identity(temp_dir.path(), &work_dir).unwrap();
    let drained =
        crate::fs::memory::drain_into_journal(&work_dir, "stage-1", &worktrees_dir.join("stage-1"))
            .unwrap();
    assert_eq!(drained.skipped_malformed, 1);
    assert_eq!(
        fs::metadata(loom_dir.join("memory-spool.jsonl"))
            .unwrap()
            .len(),
        0
    );

    let result = cleanup_worktree("stage-1", temp_dir.path(), false);
    assert!(result.is_ok(), "cleanup failed: {:?}", result.err());
    assert!(result.unwrap());
    assert!(!worktrees_dir.join("stage-1").exists());
}

#[cfg(unix)]
#[test]
fn removal_takes_the_request_names_and_never_follows_a_link() {
    let id = "0123456789abcdef0123456789abcdef";
    let temp = TempDir::new().unwrap();
    let worktree = temp.path().join("wt-real");
    let test_dir = worktree.join(".loom-test");
    fs::create_dir_all(&test_dir).unwrap();
    let outside_file = temp.path().join("outside-file.txt");
    fs::write(&outside_file, "keep-me").unwrap();
    for suffix in [".claimed.json", ".result.json", ".log", ".pending"] {
        fs::write(test_dir.join(format!("{id}{suffix}")), "x").unwrap();
    }
    fs::write(test_dir.join(format!(".{id}.tmp")), "tmp").unwrap();
    std::os::unix::fs::symlink(&outside_file, test_dir.join(format!("{id}.request.json"))).unwrap();

    remove_worktree_scaffold(&worktree).unwrap();
    assert!(!test_dir.exists(), "empty .loom-test should be removed");
    assert_eq!(fs::read_to_string(&outside_file).unwrap(), "keep-me");

    // A symlinked `.loom-test` must never be followed.
    let linked_wt = temp.path().join("wt-link");
    fs::create_dir_all(&linked_wt).unwrap();
    let outside_dir = temp.path().join("outside-dir");
    fs::create_dir_all(&outside_dir).unwrap();
    let outside_req = outside_dir.join(format!("{id}.request.json"));
    fs::write(&outside_req, "untouched").unwrap();
    std::os::unix::fs::symlink(&outside_dir, linked_wt.join(".loom-test")).unwrap();

    remove_worktree_scaffold(&linked_wt).unwrap();
    assert_eq!(fs::read_to_string(&outside_req).unwrap(), "untouched");
    assert!(fs::symlink_metadata(linked_wt.join(".loom-test")).is_ok());
}

#[test]
#[serial]
fn removal_keeps_a_projects_file_in_the_request_directory() {
    let id = "0123456789abcdef0123456789abcdef";
    let repo = setup_git_repo();
    let worktrees = repo.path().join(".worktrees");
    fs::create_dir_all(&worktrees).unwrap();
    git_ok(
        repo.path(),
        &["worktree", "add", ".worktrees/s1", "-b", "loom/s1"],
    );
    let wt = worktrees.join("s1");
    let work_dir = repo.path().join(".loom/work");
    fs::create_dir_all(&work_dir).unwrap();
    crate::git::worktree::capture_main_identity(repo.path(), &work_dir).unwrap();
    crate::git::worktree::add_settings_local_to_worktree_gitignore(repo.path()).unwrap();

    // Untracked project file beside a loom request name: request goes, project file stays and blocks removal.
    let dir = wt.join(".loom-test");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{id}.request.json")), "req").unwrap();
    fs::write(dir.join("notes.txt"), "project-untracked").unwrap();

    let err = cleanup_worktree("s1", repo.path(), false).unwrap_err();
    assert!(format!("{err:#}").contains("notes.txt"), "{err:#}");
    assert!(!dir.join(format!("{id}.request.json")).exists());
    assert_eq!(
        fs::read_to_string(dir.join("notes.txt")).unwrap(),
        "project-untracked"
    );

    // Tracked project file under `.loom-test/`: scaffold removal leaves the whole directory alone.
    fs::write(dir.join(format!("{id}.log")), "kept-when-tracked").unwrap();
    git_ok(&wt, &["add", "-f", ".loom-test/notes.txt"]);
    git_ok(&wt, &["commit", "-q", "-m", "track notes"]);
    crate::git::cleanup::worktree::remove_worktree_scaffold(&wt, repo.path()).unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("notes.txt")).unwrap(),
        "project-untracked"
    );
    assert_eq!(
        fs::read_to_string(dir.join(format!("{id}.log"))).unwrap(),
        "kept-when-tracked"
    );
}
