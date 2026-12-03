//! Tests for cleaning workspace state.

use super::*;
use crate::git::target_guard::test_support::held_repo;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_clean_state_directory_when_exists() {
    let temp_dir = TempDir::new().unwrap();
    // No config.toml anywhere under `temp_dir`, so `WorkDir::new` resolves to the
    // `.loom/work` fallback root — create the directory there.
    let work_dir = temp_dir.path().join(".loom").join("work");
    fs::create_dir_all(work_dir.join("memory")).unwrap();
    fs::write(work_dir.join("test.txt"), "test").unwrap();
    fs::write(work_dir.join("memory/stage.md"), "journal").unwrap();

    let result = clean_state_directory(temp_dir.path());
    assert!(result.is_ok());
    assert!(result.unwrap());
    assert!(!work_dir.exists());
    let archive_root = temp_dir.path().join(".loom/memory/archive");
    let archive = fs::read_dir(archive_root).unwrap().next().unwrap().unwrap();
    assert_eq!(
        fs::read_to_string(archive.path().join("memory/stage.md")).unwrap(),
        "journal"
    );
}

#[test]
fn clean_state_directory_keeps_state_when_archiving_fails() {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");
    fs::create_dir_all(work_dir.join("memory")).unwrap();
    fs::write(work_dir.join("memory/stage.md"), "journal").unwrap();
    fs::create_dir_all(temp_dir.path().join(".loom/memory")).unwrap();
    fs::write(temp_dir.path().join(".loom/memory/archive"), "blocker").unwrap();

    assert!(clean_state_directory(temp_dir.path()).is_err());

    assert!(work_dir.join("memory/stage.md").exists());
}

#[test]
fn clean_state_refuses_while_the_target_holds_an_unreviewed_move() {
    let (repo, _accepted, _moved) = held_repo(true);

    let error = begin_clean(&repo.root, true).unwrap_err();

    assert!(error.to_string().contains("loom target status"), "{error}");
    assert!(repo.work.is_dir());
    assert!(repo.work.join("target-guard.json").is_file());
}

#[test]
fn test_clean_state_directory_when_not_exists() {
    let temp_dir = TempDir::new().unwrap();

    let result = clean_state_directory(temp_dir.path());
    assert!(result.is_ok());
    assert!(!result.unwrap());
}
