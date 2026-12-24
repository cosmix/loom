use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::fs::permissions::scratch_home::ScratchHome;
use crate::models::stage::StageStatus;
use crate::orchestrator::core::stage_spawn::AgentKind;
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::TEST_LOOM_BIN;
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

/// A home, hooks directory and loom binary the launch checks accept. The last
/// two lie outside every root a session can write, so not below `/tmp`.
struct LaunchableHost {
    home: ScratchHome,
    _trusted: TempDir,
    hooks_dir: Option<std::ffi::OsString>,
}

impl LaunchableHost {
    fn new() -> Self {
        let trusted = tempfile::Builder::new()
            .prefix("spawn-grants-")
            .tempdir_in(trusted_root())
            .unwrap();
        let hooks = trusted.path().join("hooks");
        fs::create_dir(&hooks).unwrap();
        crate::fs::permissions::install_loom_hooks_to(&hooks).unwrap();
        let bin = trusted.path().join("loom");
        fs::write(&bin, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        *TEST_LOOM_BIN.lock().unwrap() = Some(bin);
        let hooks_dir = std::env::var_os("LOOM_HOOKS_DIR");
        std::env::set_var("LOOM_HOOKS_DIR", &hooks);
        Self {
            home: ScratchHome::set(),
            _trusted: trusted,
            hooks_dir,
        }
    }
}

impl Drop for LaunchableHost {
    fn drop(&mut self) {
        *TEST_LOOM_BIN.lock().unwrap() = None;
        match &self.hooks_dir {
            Some(value) => std::env::set_var("LOOM_HOOKS_DIR", value),
            None => std::env::remove_var("LOOM_HOOKS_DIR"),
        }
    }
}

fn trusted_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = match std::env::var_os("LOOM_TEST_ROOT") {
        Some(root) => PathBuf::from(root).join("trusted"),
        None if manifest.starts_with("/tmp") || manifest.starts_with(std::env::temp_dir()) => {
            PathBuf::from("/var/tmp")
        }
        None => manifest.join("target"),
    };
    fs::create_dir_all(&root).unwrap();
    root
}

fn stage_granting(entry: &str) -> Stage {
    let mut stage = Stage {
        id: "s1".to_string(),
        ..Stage::default()
    };
    stage.sandbox.filesystem = Some(crate::plan::schema::FilesystemConfig {
        allow_write: vec![entry.to_string()],
        ..Default::default()
    });
    stage
}

#[test]
#[serial]
fn every_spawn_kind_creates_the_directory_its_plan_grants() {
    let host = LaunchableHost::new();
    let repo = test_repo();
    let mut orchestrator = test_orchestrator(repo.path(), "s1");

    let knowledge = stage_granting("~/knowledge/cache");
    assert!(orchestrator
        .validate_knowledge_sandbox(&knowledge, "s1")
        .unwrap());
    for (kind, name) in [
        (AgentKind::Implementation, "stage"),
        (AgentKind::Contract, "contract"),
    ] {
        let stage = stage_granting(&format!("~/{name}/cache"));
        assert!(orchestrator.spawn_checks_passed(&stage, "session-1", kind));
    }

    for name in ["knowledge", "stage", "contract"] {
        assert!(host.home.path().join(name).join("cache").is_dir(), "{name}");
    }
}

#[test]
#[serial]
fn manual_mode_and_a_refused_plan_create_nothing() {
    let host = LaunchableHost::new();
    let repo = test_repo();
    let mut orchestrator = test_orchestrator(repo.path(), "s1");
    let mut stage = stage_granting("~/granted");
    crate::fs::stage_store::save_stage(&stage, &orchestrator.config.work_dir).unwrap();

    orchestrator.config.manual_mode = true;
    assert!(orchestrator.validate_stage_sandbox(&stage, "s1", "session-1"));
    orchestrator.config.manual_mode = false;
    stage.sandbox.enabled = Some(false);
    assert!(!orchestrator.validate_stage_sandbox(&stage, "s1", "session-1"));

    assert!(!host.home.path().join("granted").exists());
}

#[test]
#[serial]
fn a_host_the_launch_refuses_gets_no_directory_and_the_check_still_passes() {
    let host = LaunchableHost::new();
    fs::remove_dir_all(std::env::var_os("LOOM_HOOKS_DIR").unwrap()).unwrap();
    let repo = test_repo();
    let mut orchestrator = test_orchestrator(repo.path(), "s1");

    assert!(orchestrator.validate_stage_sandbox(&stage_granting("~/granted"), "s1", "session-1"));

    assert!(!host.home.path().join("granted").exists());
}
