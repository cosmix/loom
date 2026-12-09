//! [`VouchSlot`] and what [`run_checks_with`] leaves in it: the impact gate
//! sets the slot only for a conclusive passing run.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::*;
use crate::models::stage::StageStatus;
use crate::test_git::{git, TestRepo};

const STAGE: &str = "s1";

#[test]
fn take_returns_what_set_stored_then_none() {
    let slot = VouchSlot::default();
    assert_eq!(slot.take(), None);
    let files: BTreeSet<String> = ["src/a.rs".to_string()].into();
    slot.set(files.clone());
    assert_eq!(slot.take(), Some(files));
    assert_eq!(slot.take(), None);
    slot.set(BTreeSet::new());
    assert_eq!(
        slot.take(),
        Some(BTreeSet::new()),
        "an empty set is no None"
    );
}

/// A repository with a state root and the stage worktree, which changed one
/// text file on its branch. No source-graph base layer is published.
fn repository(root: &Path) -> (PathBuf, PathBuf) {
    let work_dir = root.join(".loom/work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();
    TestRepo::builder().no_seed().init_in(root);
    crate::git::worktree::capture_main_identity(root, &work_dir).unwrap();
    std::fs::write(root.join(".gitignore"), ".loom/\n.worktrees/\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "base"]);
    let worktree = root.join(".worktrees").join(STAGE);
    let path = worktree.to_str().unwrap();
    git(root, &["worktree", "add", "-q", "-b", "loom/s1", path]);
    std::fs::write(worktree.join("notes.txt"), "notes\n").unwrap();
    git(&worktree, &["add", "notes.txt"]);
    git(&worktree, &["commit", "-q", "-m", "stage work"]);
    (work_dir, worktree)
}

/// Run every check of a version 2 standard stage whose criteria run in
/// `acceptance_dir`; returns the slot's value and the impact gate's outcome.
fn run_with_slot(work_dir: &Path, acceptance_dir: &Path) -> (Option<BTreeSet<String>>, bool) {
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        status: StageStatus::Executing,
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    let checks = VerificationChecks {
        stage: &stage,
        stage_id: STAGE,
        acceptance_dir: Some(acceptance_dir),
        worktree_root: None,
        daemon_gates: true,
        fail_closed: true,
        cache: None,
        expected_policy: None,
        emit: |_, _| {},
        work_dir,
    };
    let slot = VouchSlot::default();
    let mut impact = None;
    let sink = &mut |label, checked: Result<()>| {
        if label == IMPACT_TESTS_LABEL {
            impact = Some(checked.is_ok());
        }
        Ok(())
    };
    run_checks_with(&checks, sink, Some(&slot)).expect("the checks run");
    (slot.take(), impact.expect("the impact gate ran"))
}

#[test]
#[serial_test::serial]
fn a_gate_that_errs_leaves_the_slot_unset() {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (work_dir, _) = repository(&root);
    let outside = TempDir::new().unwrap();

    let (vouched, passed) = run_with_slot(&work_dir, outside.path());

    assert!(!passed, "a gate outside any checkout errs");
    assert_eq!(vouched, None);
}

#[test]
#[serial_test::serial]
fn a_gate_with_no_conclusive_answer_leaves_the_slot_unset() {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (work_dir, worktree) = repository(&root);

    let (vouched, passed) = run_with_slot(&work_dir, &worktree);

    assert!(passed, "a change that reaches no test passes the gate");
    assert_eq!(vouched, None, "a degraded graph vouches for nothing");
}
