use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::fs::permissions::scratch_home::ScratchHome;
use crate::models::stage::StageStatus;
use crate::orchestrator::core::OrchestratorConfig;
use crate::plan::{schema::StageDefinition, ExecutionGraph};
use crate::test_git::{commit_file, git, TestRepo};
use crate::units::queue;

#[test]
fn a_failed_claims_forget_does_not_block_a_new_worktree() {
    let work = TempDir::new().unwrap();
    let claims = work.path().join("unit-claims");
    let target = work.path().join("target");
    fs::create_dir(&claims).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep.txt"), "keep").unwrap();
    symlink(&target, claims.join("s1")).unwrap();
    assert!(crate::unit_claims::forget(work.path(), "s1").is_err());

    forget_for_new_worktree(work.path(), "s1").unwrap();

    assert!(target.join("keep.txt").is_file());
}

fn test_repo() -> TempDir {
    let repo = TestRepo::builder()
        .identity("t", "t@t.com")
        .no_seed()
        .create()
        .into_temp_dir();
    let root = repo.path();
    fs::write(root.join(".git/info/exclude"), ".loom/\n.worktrees/\n").unwrap();
    commit_file(root, "seed.txt", "seed", "seed.txt");
    let work_dir = root.join(".loom").join("work");
    fs::create_dir_all(&work_dir).unwrap();
    crate::git::worktree::capture_main_identity(root, &work_dir).unwrap();
    repo
}

fn test_orchestrator(root: &Path, stage_id: &str) -> Orchestrator {
    let graph = ExecutionGraph::build(vec![StageDefinition {
        id: stage_id.to_string(),
        name: stage_id.to_string(),
        working_dir: ".".into(),
        ..Default::default()
    }])
    .unwrap();
    let config = OrchestratorConfig {
        work_dir: root.join(".loom").join("work"),
        repo_root: root.to_path_buf(),
        base_branch: Some("main".to_string()),
        enable_skill_routing: false,
        ..Default::default()
    };
    Orchestrator::new(config, graph).unwrap()
}

#[test]
#[serial]
fn only_a_new_worktree_drops_the_unit_queue() {
    let repo = test_repo();
    let root = repo.path();
    let mut orchestrator = test_orchestrator(root, "s1");
    let work = orchestrator.config.work_dir.clone();
    let stage = Stage {
        id: "s1".to_string(),
        status: StageStatus::Queued,
        ..Stage::default()
    };
    let _home = ScratchHome::set();

    queue::update(&work, "s1", |_| Ok(())).unwrap();
    assert!(orchestrator
        .resolve_worktree("s1", &stage)
        .unwrap()
        .is_some());
    assert!(queue::load(&work, "s1").unwrap().is_none());

    queue::update(&work, "s1", |_| Ok(())).unwrap();
    assert!(orchestrator
        .resolve_worktree("s1", &stage)
        .unwrap()
        .is_some());
    assert!(queue::load(&work, "s1").unwrap().is_some());

    git(root, &["worktree", "remove", "--force", ".worktrees/s1"]);
    assert!(orchestrator
        .resolve_worktree("s1", &stage)
        .unwrap()
        .is_some());
    assert!(queue::load(&work, "s1").unwrap().is_none());
}
