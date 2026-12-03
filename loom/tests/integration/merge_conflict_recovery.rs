//! Integration tests for the merge-conflict recovery work in
//! `doc/plans/PLAN-fix-merge-conflict-recovery.md`.
//!
//! These tests pair attribution-aware reconciliation with the pure CLI
//! routing helper to lock down the contract that:
//!
//! * Active merges in the main repo must NOT be silently piggybacked when
//!   they cannot be attributed to the stage being completed.
//! * `merge_stage` refuses to run when `MERGE_HEAD` is set and leaves the
//!   in-progress resolution alone.
//! * `--force-unsafe --assume-merged` checks ancestry before lying.
//! * `--force-unsafe` alone refuses when an active merge for the stage is
//!   in progress (would orphan MERGE_HEAD).
//! * Daemon reconciliation moves an unmerged completed stage to conflict while
//!   preserving a finalized merged stage.

use std::fs;
use std::path::Path;

use serial_test::serial;
use tempfile::TempDir;

use super::helpers::{git_checked, git_unchecked, TestRepo};
use loom::commands::stage::complete::{
    route_complete_for_conflicts, CompleteConflictRoute, RouteFlags,
};
use loom::fs::stage_store::{load_stage, save_stage, update_stage};
use loom::git::merge::{merge_head_exists, merge_stage, MergeBlock, MergeGate, MergeResult};
use loom::models::stage::{Stage, StageStatus, StageType};
use loom::orchestrator::merge_attribution::{
    reconcile_main_repo_active_merge, ReconciliationOutcome,
};

fn init_repo() -> TempDir {
    TestRepo::builder()
        .seed("seed.txt", "seed", "seed")
        .create()
        .into_temp_dir()
}

fn make_work_dir(repo_root: &Path) -> std::path::PathBuf {
    let work_dir = repo_root.join(".loom").join("work");
    fs::create_dir_all(work_dir.join("stages")).unwrap();
    fs::write(work_dir.join("config.toml"), "base_branch = \"main\"\n").unwrap();
    work_dir
}

fn make_stage(id: &str, status: StageStatus) -> Stage {
    let mut s = Stage::new(id.to_string(), Some(format!("test {id}")));
    s.id = id.to_string();
    s.stage_type = StageType::Standard;
    s.status = status;
    s
}

fn create_conflict_branch(stage_id: &str, repo_root: &Path) -> String {
    let branch = format!("loom/{stage_id}");
    git_checked(repo_root, &["checkout", "-b", &branch]);
    fs::write(repo_root.join("file.txt"), format!("branch-{stage_id}\n")).unwrap();
    git_checked(repo_root, &["add", "file.txt"]);
    git_checked(repo_root, &["commit", "-m", "branch"]);
    let head = String::from_utf8_lossy(&git_checked(repo_root, &["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    git_checked(repo_root, &["checkout", "main"]);
    fs::write(repo_root.join("file.txt"), "main\n").unwrap();
    git_checked(repo_root, &["add", "file.txt"]);
    git_checked(repo_root, &["commit", "-m", "main"]);
    head
}

/// Triggers a merge conflict in main against a stage branch. Leaves
/// MERGE_HEAD set on the main repo.
fn start_active_merge_in_main(stage_id: &str, repo_root: &Path) {
    let branch = format!("loom/{stage_id}");
    // The conflict makes this merge exit nonzero; MERGE_HEAD is the observable.
    git_unchecked(repo_root, &["merge", "--no-ff", &branch]);
    assert!(
        merge_head_exists(repo_root).unwrap(),
        "test setup must leave MERGE_HEAD set"
    );
}

#[test]
#[serial]
fn force_unsafe_refuses_when_merge_head_present_in_main_repo() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    create_conflict_branch("stage-x", root);
    start_active_merge_in_main("stage-x", root);

    let stage = make_stage("stage-x", StageStatus::Executing);
    let route = route_complete_for_conflicts(
        &stage,
        &[],
        std::slice::from_ref(&stage),
        root,
        &work_dir,
        RouteFlags {
            daemon_running: false,
            force_unsafe: true, // force_unsafe alone
            assume_merged: false,
        },
    )
    .unwrap();
    assert!(
        matches!(route, CompleteConflictRoute::Refuse { .. }),
        "unexpected route: {route:?}"
    );
}

#[test]
#[serial]
fn force_unsafe_assume_merged_refuses_when_commit_not_ancestor() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    let stranded_sha = create_conflict_branch("stranded-stage", root);
    // No merge into main — branch HEAD is not an ancestor of main.

    let mut stage = make_stage("stranded-stage", StageStatus::Completed);
    stage.completed_commit = Some(stranded_sha);

    let route = route_complete_for_conflicts(
        &stage,
        &[],
        std::slice::from_ref(&stage),
        root,
        &work_dir,
        RouteFlags {
            daemon_running: false,
            force_unsafe: true,
            assume_merged: true, // assume_merged
        },
    )
    .unwrap();
    assert!(
        matches!(route, CompleteConflictRoute::Refuse { .. }),
        "unexpected route: {route:?}"
    );
}

#[test]
#[serial]
fn force_unsafe_assume_merged_succeeds_when_commit_is_ancestor() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    // Create a branch and merge it into main for real.
    git_checked(root, &["checkout", "-b", "loom/landed"]);
    fs::write(root.join("a.rs"), "ok").unwrap();
    git_checked(root, &["add", "a.rs"]);
    git_checked(root, &["commit", "-m", "feat"]);
    git_checked(root, &["checkout", "main"]);
    git_checked(root, &["merge", "--no-ff", "-m", "merge", "loom/landed"]);

    let head = loom::git::branch::get_branch_head("loom/landed", root).unwrap();
    let mut stage = make_stage("landed", StageStatus::Completed);
    stage.completed_commit = Some(head);

    let route = route_complete_for_conflicts(
        &stage,
        &[],
        std::slice::from_ref(&stage),
        root,
        &work_dir,
        RouteFlags {
            daemon_running: false,
            force_unsafe: true,
            assume_merged: true,
        },
    )
    .unwrap();
    assert!(
        matches!(
            route,
            CompleteConflictRoute::ForceUnsafeAssumeMergedVerified { .. }
        ),
        "unexpected route: {route:?}"
    );
}

#[test]
#[serial]
fn merge_stage_refuses_when_merge_head_set_main_repo() {
    let repo = init_repo();
    let root = repo.path();

    create_conflict_branch("blockee", root);
    start_active_merge_in_main("blockee", root);

    let work_dir = make_work_dir(root);
    let result = merge_stage("blockee", "main", root, &work_dir, MergeGate::Enforce);
    assert!(
        matches!(
            result,
            Ok(MergeResult::Blocked(MergeBlock::OperatorOperation { .. }))
        ),
        "merge_stage must refuse with active MERGE_HEAD, got {result:?}"
    );
    assert!(
        merge_head_exists(root).unwrap(),
        "guard must NOT abort the existing merge"
    );
}

#[test]
#[serial]
fn complete_routes_merge_blocked_to_resolver_same_as_merge_conflict() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    let stage_a = make_stage("merge-conflict-stage", StageStatus::MergeConflict);
    let stage_b = make_stage("merge-blocked-stage", StageStatus::MergeBlocked);

    let route_a = route_complete_for_conflicts(
        &stage_a,
        &[],
        std::slice::from_ref(&stage_a),
        root,
        &work_dir,
        RouteFlags::default(),
    )
    .unwrap();
    let route_b = route_complete_for_conflicts(
        &stage_b,
        &[],
        std::slice::from_ref(&stage_b),
        root,
        &work_dir,
        RouteFlags::default(),
    )
    .unwrap();

    assert!(matches!(
        route_a,
        CompleteConflictRoute::SpawnResolver { .. }
    ));
    assert!(matches!(
        route_b,
        CompleteConflictRoute::SpawnResolver { .. }
    ));
}

#[test]
#[serial]
fn complete_completed_with_active_merge_reverts_only_an_unmerged_stage() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    create_conflict_branch("phantom-stage", root);
    start_active_merge_in_main("phantom-stage", root);

    // Unmerged: revert + spawn. Merged, so final: refused, never reopened.
    let mut stage = make_stage("phantom-stage", StageStatus::Completed);
    for merged in [false, true] {
        stage.merged = merged;
        let stages = std::slice::from_ref(&stage);
        let route = route_complete_for_conflicts(
            &stage,
            &[],
            stages,
            root,
            &work_dir,
            RouteFlags::default(),
        );
        let route = route.unwrap();
        let revert = matches!(route, CompleteConflictRoute::RevertAndSpawnResolver { .. });
        let refuse = matches!(route, CompleteConflictRoute::Refuse { .. });
        assert_eq!((revert, refuse), (!merged, merged), "{route:?}");
    }
}

#[test]
#[serial]
fn complete_completed_with_active_merge_returns_daemon_managed_when_daemon_running() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    create_conflict_branch("dm-stage", root);
    start_active_merge_in_main("dm-stage", root);

    let stage = make_stage("dm-stage", StageStatus::Completed);
    let route = route_complete_for_conflicts(
        &stage,
        &[],
        std::slice::from_ref(&stage),
        root,
        &work_dir,
        RouteFlags {
            daemon_running: true, // daemon running
            force_unsafe: false,
            assume_merged: false,
        },
    )
    .unwrap();
    assert!(
        matches!(route, CompleteConflictRoute::DaemonManaged { .. }),
        "unexpected route: {route:?}"
    );
}

#[test]
#[serial]
fn daemon_reconcile_moves_only_an_unmerged_completed_stage_to_conflict() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);
    let stranded = create_conflict_branch("phantom", root);
    start_active_merge_in_main("phantom", root);

    // Merged, so final: left alone. Then unmerged: moved to MergeConflict.
    let mut stage = make_stage("phantom", StageStatus::Completed);
    stage.completed_commit = Some(stranded);
    stage.merged = true;
    save_stage(&stage, &work_dir).unwrap();
    let outcome = reconcile_main_repo_active_merge(root, &work_dir).unwrap();
    assert!(
        matches!(outcome, ReconciliationOutcome::AttributedNoOp { .. }),
        "{outcome:?}"
    );
    let after = load_stage("phantom", &work_dir).unwrap();
    assert_eq!((after.status, after.merged), (StageStatus::Completed, true));
    assert!(!after.merge_conflict);

    update_stage("phantom", &work_dir, |s| {
        s.merged = false;
        Ok(())
    })
    .unwrap();
    let outcome = reconcile_main_repo_active_merge(root, &work_dir).unwrap();
    assert!(
        matches!(&outcome, ReconciliationOutcome::StageMutated { new_status, .. }
            if *new_status == StageStatus::MergeConflict),
        "{outcome:?}"
    );
    let after = load_stage("phantom", &work_dir).unwrap();
    assert_eq!(after.status, StageStatus::MergeConflict);
    assert!(!after.merged);
    assert!(after.merge_conflict);
}

#[test]
#[serial]
fn daemon_reconcile_does_not_attribute_unrelated_merge_to_other_stages() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    create_conflict_branch("only-this-stage", root);
    start_active_merge_in_main("only-this-stage", root);

    let mut stage_a = make_stage("only-this-stage", StageStatus::Executing);
    stage_a.merged = false;
    let mut stage_b = make_stage("untouched-stage", StageStatus::Completed);
    stage_b.merged = true; // would be a phantom merge if reconcile mis-attributed
    save_stage(&stage_a, &work_dir).unwrap();
    save_stage(&stage_b, &work_dir).unwrap();

    // reconcile must NOT touch stage-b.
    let _ = reconcile_main_repo_active_merge(root, &work_dir).unwrap();
    let after_b = load_stage("untouched-stage", &work_dir).unwrap();
    assert_eq!(after_b.status, StageStatus::Completed);
    assert!(after_b.merged);
}

#[test]
#[serial]
fn daemon_reconcile_no_active_merge_returns_no_op() {
    let repo = init_repo();
    let root = repo.path();
    let work_dir = make_work_dir(root);

    let outcome = reconcile_main_repo_active_merge(root, &work_dir).unwrap();
    assert_eq!(outcome, ReconciliationOutcome::NoActiveMerge);
}

mod unattributed_merge;
