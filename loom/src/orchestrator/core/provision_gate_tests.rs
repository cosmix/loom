//! Tests for [`Orchestrator::pre_spawn_gates_passed`]: the before-stage checks run
//! first, then the snapshot's provision entries; a failure of either blocks the stage.

use super::*;
use crate::fs::stage_store::{load_stage, save_stage};
use crate::models::failure::FailureType;
use crate::models::stage::{StageStatus, TruthCheck};
use crate::orchestrator::busy::BusyOp;
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::provision::write_provision_snapshot;
use crate::orchestrator::tick::{self, Phase};
use crate::plan::ExecutionGraph;
use crate::process::sandbox_probe::confined_commands_runnable;
use crate::test_git::{git, TestRepo};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// A scratch `.loom/work` directory. The provision snapshot is merged into its
/// `config.toml`, never written over it.
fn work_dir() -> TempDir {
    let temp = TempDir::new().unwrap();
    prepare_work_dir(temp.path());
    temp
}

fn prepare_work_dir(root: &Path) -> PathBuf {
    let work = root.join(".loom").join("work");
    fs::create_dir_all(&work).unwrap();
    work
}

fn orchestrator_for(work_dir: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

fn entry(command: &str) -> ProvisionEntry {
    ProvisionEntry {
        working_dir: ".".to_string(),
        command: command.to_string(),
    }
}

/// A Queued stage `alpha`, saved under `work`.
fn queued_stage(work: &Path, before_stage: Vec<TruthCheck>) -> Stage {
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Queued;
    stage.before_stage = before_stage;
    save_stage(&stage, work).unwrap();
    stage
}

/// Run the gate for a Queued `alpha` whose snapshot holds `commands`, with
/// `worktree` as the stage worktree: in the repository that registers it, or
/// beside a plain directory no repository does. Returns the gate's answer and
/// the stage as the gate left it on disk.
fn gate(commands: &[&str], before_stage: Vec<TruthCheck>, worktree: &Path) -> (bool, Stage) {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = worktree
        .parent()
        .filter(|parent| parent.ends_with(".worktrees"))
        .and_then(Path::parent)
        .unwrap_or(temp.path());
    let work = prepare_work_dir(root);
    let entries: Vec<ProvisionEntry> = commands.iter().map(|c| entry(c)).collect();
    write_provision_snapshot(&work, &entries).unwrap();
    let stage = queued_stage(&work, before_stage);
    let mut orchestrator = orchestrator_for(&work, root);

    let passed = orchestrator
        .pre_spawn_gates_passed(&stage, worktree, "main")
        .unwrap();

    (passed, load_stage("alpha", &work).unwrap())
}

/// A stage worktree the repository around it registers.
struct StageRepo {
    _temp: TempDir,
    worktree: PathBuf,
}

impl StageRepo {
    fn path(&self) -> &Path {
        &self.worktree
    }
}

/// `.worktrees/alpha` over the current commit of the repository at `temp`.
fn with_stage_worktree(temp: TempDir) -> StageRepo {
    let root = temp.path().canonicalize().unwrap();
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "loom/alpha",
            ".worktrees/alpha",
        ],
    );
    let work = prepare_work_dir(&root);
    crate::git::worktree::capture_main_identity(&root, &work).unwrap();
    StageRepo {
        worktree: root.join(".worktrees").join("alpha"),
        _temp: temp,
    }
}

/// A git repository committing a `.gitignore` that holds `node_modules/`.
fn seeded_repo() -> TempDir {
    TestRepo::builder()
        .identity("t", "t@t")
        .seed(".gitignore", "node_modules/\n", "seed")
        .create()
        .into_temp_dir()
}

/// The stage worktree of a [`seeded_repo`].
fn repo_ignoring_node_modules() -> StageRepo {
    with_stage_worktree(seeded_repo())
}

/// The stage worktree of a [`seeded_repo`] that also commits `path` with the
/// content `seed`.
fn repo_tracking(path: &str) -> StageRepo {
    let repo = seeded_repo();
    let file = repo.path().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "seed\n").unwrap();
    git(repo.path(), &["add", path]);
    git(repo.path(), &["commit", "-q", "-m", "track"]);
    with_stage_worktree(repo)
}

fn failing_check() -> TruthCheck {
    TruthCheck {
        command: "false".to_string(),
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: Some(0),
        timeout_secs: None,
        description: Some("the pre-condition holds".to_string()),
        exclusive: false,
    }
}

#[test]
#[serial_test::serial]
fn a_failing_provision_blocks_the_stage_with_its_reason() {
    let worktree = TempDir::new().unwrap();

    let (passed, stage) = gate(&["exit 3"], Vec::new(), worktree.path());

    assert!(!passed);
    assert_eq!(stage.status, StageStatus::Blocked);
    let reason = stage.close_reason.expect("the block records its reason");
    assert!(
        reason.starts_with("provision `exit 3` in `.` failed"),
        "{reason}"
    );
    let info = stage.failure_info.expect("the block records failure info");
    assert_eq!(info.failure_type, FailureType::InfrastructureError);
}

#[test]
#[serial_test::serial]
fn a_failing_before_stage_check_blocks_before_provisioning() {
    let worktree = TempDir::new().unwrap();

    let (passed, stage) = gate(
        &["touch provisioned"],
        vec![failing_check()],
        worktree.path(),
    );

    assert!(!passed);
    assert_eq!(stage.status, StageStatus::Blocked);
    assert!(!worktree.path().join("provisioned").exists());
}

#[test]
#[serial_test::serial]
fn a_snapshot_without_entries_leaves_the_gate_to_before_stage() {
    let worktree = TempDir::new().unwrap();

    let (passed, stage) = gate(&[], Vec::new(), worktree.path());

    assert!(passed);
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.close_reason, None);
}

#[test]
#[serial_test::serial]
fn a_passing_provision_runs_in_the_worktree() {
    if !confined_commands_runnable() {
        return;
    }
    let worktree = TempDir::new().unwrap();

    let (passed, stage) = gate(&["touch provisioned"], Vec::new(), worktree.path());

    assert!(passed);
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(worktree.path().join("provisioned").exists());
}

#[test]
#[serial_test::serial]
fn a_provision_that_leaves_an_unignored_file_blocks_the_stage() {
    if !confined_commands_runnable() {
        return;
    }
    let repo = repo_ignoring_node_modules();
    let command = "mkdir -p node_modules && touch node_modules/x && touch provisioned";

    let (passed, stage) = gate(&[command], Vec::new(), repo.path());

    assert!(!passed);
    assert_eq!(stage.status, StageStatus::Blocked);
    let info = stage.failure_info.expect("the block records failure info");
    assert_eq!(info.failure_type, FailureType::InfrastructureError);
    let reason = stage.close_reason.expect("the block records its reason");
    assert!(reason.contains("provisioned"), "{reason}");
    assert!(
        reason.contains("may write only files git ignores"),
        "{reason}"
    );
    assert!(!reason.contains("node_modules"), "{reason}");
}

#[test]
#[serial_test::serial]
fn an_unignored_file_name_reaches_the_reason_without_its_escape_bytes() {
    if !confined_commands_runnable() {
        return;
    }
    let repo = repo_ignoring_node_modules();

    let (passed, stage) = gate(
        &["touch \"$(printf 'evil\\033[2Jname')\""],
        Vec::new(),
        repo.path(),
    );

    assert!(!passed);
    let reason = stage.close_reason.expect("the block records its reason");
    assert!(reason.contains("worktree: evil [2Jname;"), "{reason:?}");
    assert!(!reason.contains('\x1b'), "{reason:?}");
    let info = stage.failure_info.expect("the block records failure info");
    assert!(
        info.evidence.iter().all(|line| !line.contains('\x1b')),
        "{:?}",
        info.evidence
    );
}

/// Calling `run_provision` outside `busy::while_busy` writes no tick, so this fails.
#[test]
#[serial_test::serial]
fn provisioning_stamps_the_daemon_tick() {
    if !confined_commands_runnable() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let work = TempDir::new().unwrap();
    let worktree = TempDir::new().unwrap();
    assert!(tick::read(work.path()).unwrap().is_none());

    provision_worktree(work.path(), "stage-a", &[entry("true")], worktree.path()).unwrap();

    let stamped = tick::read(work.path())
        .unwrap()
        .expect("provisioning stamps the daemon tick");
    assert_eq!(stamped.phase, Some(Phase::Spawning));
}

#[test]
#[serial_test::serial]
fn a_provision_that_writes_only_ignored_files_spawns() {
    if !confined_commands_runnable() {
        return;
    }
    let repo = repo_ignoring_node_modules();

    let (passed, stage) = gate(
        &["mkdir -p node_modules && touch node_modules/x"],
        Vec::new(),
        repo.path(),
    );

    assert!(passed);
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(repo.path().join("node_modules").join("x").exists());
}

#[test]
#[serial_test::serial]
fn a_retry_does_not_count_its_own_earlier_unignored_files() {
    if !confined_commands_runnable() {
        return;
    }
    let repo = repo_ignoring_node_modules();
    fs::write(repo.path().join("provisioned"), "").unwrap();

    let (passed, _) = gate(&["touch provisioned"], Vec::new(), repo.path());

    assert!(passed);
}

#[test]
#[serial_test::serial]
fn the_gate_reads_the_snapshot_not_the_plan() {
    if !confined_commands_runnable() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let worktree = TempDir::new().unwrap();
    let plan = temp.path().join("PLAN.md");
    fs::write(
        &plan,
        "```yaml\nloom:\n  version: 2\n  provision:\n    - working_dir: \".\"\n      \
         command: \"touch from-plan\"\n  stages: []\n```\n",
    )
    .unwrap();
    let stage = queued_stage(&work, Vec::new());
    let mut orchestrator = orchestrator_for(&work, temp.path());
    write_provision_snapshot(&work, &[entry("touch from-snapshot")]).unwrap();
    let config_path = work.join("config.toml");
    let mut config = fs::read_to_string(&config_path).unwrap();
    config.push_str(&format!(
        "\n[plan]\nsource_path = {:?}\n",
        plan.display().to_string()
    ));
    fs::write(&config_path, config).unwrap();

    let passed = orchestrator
        .pre_spawn_gates_passed(&stage, worktree.path(), "main")
        .unwrap();

    assert!(passed);
    assert!(worktree.path().join("from-snapshot").exists());
    assert!(!worktree.path().join("from-plan").exists());
}

#[path = "provision_gate_pin_tests.rs"]
mod pin_tests;

#[path = "provision_gate_tracked_tests.rs"]
mod tracked_tests;

/// Without the gate's claim check no record is written and nothing is held.
#[test]
#[serial_test::serial]
fn the_gate_records_the_unit_claims() {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let work = prepare_work_dir(temp.path());
    write_provision_snapshot(&work, &[]).unwrap();
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Queued;
    stage.unit_record.units = vec![crate::models::stage::UnitSpec {
        id: "u-one".into(),
        owns: vec!["src/one.rs".into()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "briefs/u-one.md".into(),
        after: Vec::new(),
        lane: crate::models::stage::Lane::Haiku,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }];
    save_stage(&stage, &work).unwrap();
    let worktree = TempDir::new().unwrap();

    let passed = orchestrator_for(&work, temp.path())
        .pre_spawn_gates_passed(&stage, worktree.path(), "main")
        .unwrap();

    assert!(passed);
    let record = crate::unit_claims::load(&work, "alpha").unwrap();
    assert!(record.expect("a record").units.contains_key("u-one"));
}
