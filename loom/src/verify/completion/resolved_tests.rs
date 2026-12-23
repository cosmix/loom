//! What each caller of the resolver's completion checks gets when a detector
//! cannot run.

use crate::process::sandbox_probe::skip_without_confinement;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::*;
use crate::context::graph_store::GraphStore;
use crate::context::store::CACHE_RELATIVE_DIR;
use crate::fs::stage_store::save_stage;
use crate::plan::schema::AcceptanceCriterion;
use crate::test_git::{git, TestRepo};

const STAGE: &str = "s1";

/// A stage worktree in merge resolution with committed work. A regular file
/// sits where the source graph's base layers are listed: the merge and
/// knowledge checks pass, and both detectors fail building their graph.
fn resolved_stage_with_broken_detector(root: &Path) -> (Stage, PathBuf) {
    let work_dir = root.join(".loom/work");
    std::fs::create_dir_all(work_dir.join("stages")).unwrap();
    TestRepo::builder().no_seed().init_in(root);
    crate::git::worktree::capture_main_identity(root, &work_dir).unwrap();
    std::fs::write(root.join(".gitignore"), ".loom/\n.worktrees/\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "base"]);
    let worktree = root.join(".worktrees").join(STAGE);
    git(
        root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "loom/s1",
            worktree.to_str().unwrap(),
        ],
    );
    std::fs::write(worktree.join("b.txt"), "b\n").unwrap();
    git(&worktree, &["add", "b.txt"]);
    git(&worktree, &["commit", "-q", "-m", "stage work"]);
    let base_dir = GraphStore::new(&root.join(CACHE_RELATIVE_DIR), &work_dir).base_dir();
    std::fs::create_dir_all(base_dir.parent().unwrap()).unwrap();
    std::fs::write(&base_dir, "not a directory").unwrap();
    let stage = Stage {
        id: STAGE.to_owned(),
        name: STAGE.to_owned(),
        status: StageStatus::MergeConflict,
        completed_commit: Some(git(&worktree, &["rev-parse", "HEAD"])),
        ..Stage::default()
    };
    save_stage(&stage, &work_dir).unwrap();
    (stage, work_dir)
}

#[test]
#[serial_test::serial]
fn the_daemon_refuses_a_landing_its_detectors_could_not_check() {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (stage, work_dir) = resolved_stage_with_broken_detector(&root);

    let error = verify_resolved_completion(&stage, &work_dir, |_, _| {}).unwrap_err();

    assert!(
        format!("{error:#}").contains("Wiring detection could not run"),
        "{error:#}"
    );
}

#[test]
#[serial_test::serial]
fn failed_acceptance_names_only_the_failing_commands() {
    if skip_without_confinement() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (mut stage, work_dir) = resolved_stage_with_broken_detector(&root);
    stage.acceptance = ["exit 0", "exit 3", "exit 4"]
        .map(|command| AcceptanceCriterion::Simple(command.to_owned()))
        .to_vec();

    let error = verify_resolved_completion(&stage, &work_dir, |_, _| {}).unwrap_err();

    assert!(
        format!("{error:#}").ends_with("failed for stage 's1': exit 3; exit 4"),
        "{error:#}"
    );
}

/// An unreviewed resolution costs no acceptance run: the criterion here would
/// fail, and only the review gate is named.
#[test]
#[serial_test::serial]
fn the_review_gate_is_checked_before_the_criteria_run() {
    use crate::models::stage::StageType;
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (_, work_dir) = resolved_stage_with_broken_detector(&root);
    std::fs::write(work_dir.join("orchestrator.lock"), "").unwrap();
    let stage = update_stage(STAGE, &work_dir, |saved| {
        saved.plan_version = 2;
        saved.stage_type = StageType::Standard;
        saved.acceptance = vec![AcceptanceCriterion::Simple("exit 3".to_owned())];
        Ok(())
    })
    .unwrap();

    let error = verify_resolved_completion(&stage, &work_dir, |_, _| {}).unwrap_err();

    assert!(lacks_only_a_review(&error), "{error:#}");
}

#[test]
#[serial_test::serial]
fn the_failing_command_list_is_bounded() {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let failing = |command: String| {
        CriterionResult::new(
            command,
            false,
            String::new(),
            String::new(),
            Some(1),
            std::time::Duration::ZERO,
            false,
        )
    };
    let results: Vec<_> = (0..40)
        .map(|index| failing(format!("run-{index} {}", "x".repeat(500))))
        .collect();

    let listed = failed_commands(&results);

    assert_eq!(listed.chars().count(), 1024);
    assert!(listed.starts_with("run-0 "), "{listed}");
    assert!(listed.ends_with('…'), "{listed}");
    assert!(listed.split("; ").all(|one| one.chars().count() <= 200));
}

thread_local! {
    static EMITTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn record_emitted(_: OutputStream, line: &str) {
    EMITTED.with(|emitted| emitted.borrow_mut().push(line.to_owned()));
}

/// A stage session's `loom check` stores passes the same fingerprint would
/// answer; the landing gate reruns the criterion regardless.
#[test]
#[serial_test::serial]
fn a_pass_a_check_cached_does_not_answer_the_landing_gate() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (_, work_dir) = resolved_stage_with_broken_detector(&root);
    let stage = update_stage(STAGE, &work_dir, |saved| {
        saved.acceptance = vec![AcceptanceCriterion::Simple("true".to_owned())];
        Ok(())
    })
    .unwrap();
    let worktree = root.join(".worktrees").join(STAGE);
    let dir = resolve_acceptance_dir(Some(&worktree), stage.working_dir.as_deref()).unwrap();
    let check = CriteriaConfig::default()
        .with_plan_confinement(plan_confinement(&work_dir))
        .with_cache_dir(&work_dir)
        .with_cache_policy(crate::verify::criteria::CachePolicy::Use)
        .with_tree_root(Some(worktree.as_path()));
    let run_check = || run_acceptance_with_config(&stage, dir.as_deref(), &check).unwrap();
    run_check();
    assert!(
        run_check().results()[0].cached,
        "the fixture never reaches the pass cache"
    );

    verify_resolved_completion_for_operator(&stage, &work_dir, record_emitted).unwrap();

    let emitted = EMITTED.with(|emitted| emitted.borrow().join("\n"));
    assert!(
        emitted.contains("All acceptance criteria passed"),
        "{emitted}"
    );
    assert!(!emitted.contains("(cached)"), "{emitted}");
}

#[test]
#[serial_test::serial]
fn an_operator_is_warned_and_keeps_the_decision() {
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let (stage, work_dir) = resolved_stage_with_broken_detector(&root);

    verify_resolved_completion_for_operator(&stage, &work_dir, |_, _| {}).unwrap();
}

/// The landing gate grants a knowledge-distill stage's criteria the plan's
/// memory journals, and no other stage's.
#[test]
#[serial_test::serial]
fn only_a_distill_landing_runs_with_the_memory_journals() {
    use crate::models::stage::{CommandConfinement, StageType};
    use crate::verify::criteria::memory_journals_grant;
    let _env = crate::test_cache_env::CacheEnv::pin();
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap().join("repo");
    let work_dir = root.join(".loom/work");
    std::fs::create_dir_all(work_dir.join("memory")).unwrap();
    TestRepo::builder().no_seed().init_in(&root);
    let worktree = root.join(".worktrees").join(STAGE);
    let stage = |stage_type| {
        let mut stage = Stage::new(STAGE.to_string(), None);
        stage.stage_type = stage_type;
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage
    };
    let journals = |stage: &Stage| {
        acceptance_config(stage, &work_dir, &worktree)
            .unwrap()
            .memory_journals
    };

    let distill = stage(StageType::KnowledgeDistill);
    let grant = memory_journals_grant(&distill, &work_dir).unwrap();
    assert!(grant.is_some(), "the state root holds journals");
    assert_eq!(journals(&distill), grant);
    assert_eq!(journals(&stage(StageType::Standard)), None);
}
