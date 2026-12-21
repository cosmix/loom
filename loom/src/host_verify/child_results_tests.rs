use std::path::Path;
use std::time::Duration;

use serial_test::serial;

use super::child::{run_job, JobTree};
use super::child_progress::Progress;
use super::child_results::{held_outcome, open, rerun_of, run_by_name, GateJob};
use super::results::{self, CheckPlan, CheckResult, ExecutedCheck, Rerun, RunClass, TreeRef};
use super::tests_complete_support::{Fixture, STAGE};
use super::{JobKind, JobState, RunOrigin};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};
use crate::verify::contracts::changes::stage_base;
use crate::verify::criteria::{CachePolicy, CriteriaConfig, CriterionResult};

#[test]
fn a_held_check_is_recorded_as_kept_with_no_command_run() {
    let result = CheckResult {
        passed: true,
        tree: TreeRef {
            head: "123456789abcdef".into(),
            tree_digest: "old-tree".into(),
        },
        contract: "contract".into(),
        execution: None,
        rerun: Rerun::Whole,
        job_id: "job-previous".into(),
    };

    let outcome = held_outcome(0, "pytest test_fixture.py", &result);

    assert_eq!(outcome.label, "acceptance-0");
    assert_eq!(outcome.origin, Some(RunOrigin::Kept));
    assert!(outcome.passed);
    assert_eq!(outcome.duration_ms, None);
    assert_eq!(outcome.log, None);
    assert_eq!(
        outcome.summary,
        "  ✓ held: passed on 123456789 in job job-previous: pytest test_fixture.py"
    );
}

const PYTEST_FAILED: &str = "\
F                                                                        [100%]
=================================== FAILURES ===================================
_______________________________ test_beta_fails ________________________________

    def test_beta_fails():
>       assert add(2, 2) == 5, \"deliberate failure\"
E       AssertionError: deliberate failure
E       assert 4 == 5
E        +  where 4 = add(2, 2)

test_fixture.py:10: AssertionError
=========================== short test summary info ============================
FAILED test_fixture.py::test_beta_fails - AssertionError: deliberate failure
1 failed in 0.01s
";

#[test]
fn a_failed_run_of_one_plain_invocation_records_its_failed_tests() {
    let command = "pytest test_fixture.py";
    let cwd = Path::new(".");
    let mut result = CriterionResult::new(
        command.into(),
        false,
        PYTEST_FAILED.into(),
        String::new(),
        Some(1),
        Duration::ZERO,
        false,
    );
    assert_eq!(
        rerun_of(command, cwd, &result),
        Rerun::Tests(vec!["test_fixture.py::test_beta_fails".into()])
    );
    assert_eq!(
        rerun_of("true && pytest test_fixture.py", cwd, &result),
        Rerun::Whole
    );
    result.success = true;
    assert_eq!(rerun_of(command, cwd, &result), Rerun::Whole);
    result.success = false;
    result.timed_out = true;
    assert_eq!(rerun_of(command, cwd, &result), Rerun::Whole);
    result.timed_out = false;
    result.output_complete = false;
    assert_eq!(rerun_of(command, cwd, &result), Rerun::Whole);
    result.output_complete = true;
    result.stdout = "unexpected output".into();
    assert_eq!(rerun_of(command, cwd, &result), Rerun::Whole);
}

fn unconfined(stage_type: StageType, command: &str) -> Fixture {
    let fx = Fixture::new(stage_type, 1);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.acceptance = vec![AcceptanceCriterion::Simple(command.into())];
        Ok(())
    })
    .expect("set the unconfined criterion");
    fx
}

#[test]
#[serial]
fn a_forced_run_marks_a_pass_it_executed_again() {
    let fx = unconfined(StageType::Standard, "true");
    let first = fx.record(JobKind::Check, JobState::Running);
    let first = run_job(&fx.work_dir, STAGE, &first.id).unwrap();
    assert!(first.passed, "{first:?}");
    let mut record = fx.record(JobKind::Check, JobState::Running);
    record.cache = CachePolicy::Refresh;
    let stage = fx.load_stage();
    let tree = JobTree::resolve(&stage, &fx.work_dir).unwrap();
    let cache = record.cache;
    let config = CriteriaConfig::default().with_cache_policy(cache);
    let job = GateJob {
        work_dir: &fx.work_dir,
        stage: &stage,
        tree: &tree,
        record: &record,
        config: &config,
        cache,
    };

    let plan = open(&job).unwrap();
    let facts = results::load_run_facts(&fx.work_dir, STAGE, &record.id)
        .unwrap()
        .unwrap();

    assert_eq!(plan.class, RunClass::Forced);
    assert_eq!(plan.plans, [CheckPlan::Run]);
    assert_eq!(facts.class, RunClass::Forced);
    let [fact] = facts.criteria.as_slice() else {
        panic!("expected one criterion fact, got {facts:?}");
    };
    assert_eq!(fact.label, "acceptance-0");
    assert!(fact.held_pass);
    assert_eq!(fact.by_name, None);
}

#[test]
#[serial]
fn a_tree_that_moved_stores_nothing() {
    let fx = unconfined(StageType::Standard, "printf changed > changed.txt");
    let stage = fx.load_stage();
    let tree = JobTree::resolve(&stage, &fx.work_dir).unwrap();
    let base = stage_base(&tree.git, &fx.work_dir).unwrap();
    let record = fx.record(JobKind::Check, JobState::Running);

    let result = run_job(&fx.work_dir, STAGE, &record.id).unwrap();

    assert!(fx.worktree.join("changed.txt").exists());
    assert!(!result.passed, "{result:?}");
    assert!(
        result.error.as_deref().unwrap().contains("tree digest"),
        "{result:?}"
    );
    assert!(results::load(&fx.work_dir, STAGE, &base).unwrap().is_none());
}

#[test]
#[serial]
fn a_knowledge_stage_job_holds_and_stores_nothing() {
    let fx = unconfined(StageType::Knowledge, "test -f .gitignore");
    let stage = fx.load_stage();
    let tree = JobTree::resolve(&stage, &fx.work_dir).unwrap();
    let base = stage_base(&tree.git, &fx.work_dir).unwrap();
    let record = fx.record(JobKind::Check, JobState::Running);
    let config = CriteriaConfig::default().with_cache_policy(record.cache);
    let job = GateJob {
        work_dir: &fx.work_dir,
        stage: &stage,
        tree: &tree,
        record: &record,
        config: &config,
        cache: record.cache,
    };
    let plan = open(&job).unwrap();
    assert!(plan.base.is_none());
    assert_eq!(plan.class, RunClass::First);
    assert_eq!(plan.plans, [CheckPlan::Run]);
    assert!(plan.keys[0].holdable);
    let executed = ExecutedCheck {
        key: plan.keys[0].clone(),
        passed: true,
        rerun: Rerun::Whole,
        job_id: "previous".into(),
    };
    results::record(
        &fx.work_dir,
        STAGE,
        &record.id,
        &base,
        &plan.tree_ref,
        &[executed],
        true,
    )
    .unwrap();
    let load = || results::load(&fx.work_dir, STAGE, &base).unwrap().unwrap();
    let before = load();

    let result = run_job(&fx.work_dir, STAGE, &record.id).unwrap();

    assert!(result.passed, "{result:?}");
    assert_eq!(result.criteria[0].origin, Some(RunOrigin::Ran));
    assert_eq!(load(), before);
}

/// A runner stub that reports one passing test whatever it is asked for.
fn short_pass_job(fx: &Fixture) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let bin = fx.worktree.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let stub = bin.join("pytest");
    std::fs::write(&stub, "#!/bin/sh\necho '1 passed in 0.01s'\n").unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let stage = fx.load_stage();
    let tree = JobTree::resolve(&stage, &fx.work_dir).unwrap();
    let record = fx.record(JobKind::Check, JobState::Running);
    let config = CriteriaConfig::default().with_cache_policy(record.cache);
    let job = GateJob {
        work_dir: &fx.work_dir,
        stage: &stage,
        tree: &tree,
        record: &record,
        config: &config,
        cache: record.cache,
    };
    let progress = Progress::new(&fx.work_dir, STAGE, &record.id);
    let two = ["a.py::t1".to_string(), "a.py::t2".to_string()];
    let one = ["a.py::t1".to_string()];
    let short = run_by_name(&job, 0, &two, &progress);
    let exact = run_by_name(&job, 0, &one, &progress);
    assert_eq!(exact, Some(1));
    short.is_none()
}

#[test]
#[serial]
fn a_narrowed_pass_that_ran_fewer_tests_than_names_is_not_accepted() {
    let fx = unconfined(StageType::Standard, "./bin/pytest -q");
    assert!(short_pass_job(&fx));
}
