use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serial_test::serial;
use tempfile::TempDir;

use super::child::{run_job, JobTree};
use super::child_policy::INTEGRITY_LABEL;
use super::child_progress::Progress;
use super::child_results::{
    held_outcome, open, record_by_name, rerun_note, rerun_of, run, run_by_name, store, GateJob,
};
use super::results::{self, CheckPlan, CheckResult, ExecutedCheck, Rerun, RunClass, TreeRef};
use super::tests_complete_support::{Fixture, STAGE};
use super::{JobKind, JobRecord, JobState, RunOrigin};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};
use crate::testrun::{registry, UNPROVEN_RERUN_MARK};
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
    let two = ["a.py::t1".to_string(), "a.py::t2".to_string()];
    let one = ["a.py::t1".to_string()];
    let short = run_by_name(&job, 0, &two);
    let exact = run_by_name(&job, 0, &one);
    assert_eq!(exact.map(|by_name| by_name.count), Some(1));
    short.is_none()
}

#[test]
#[serial]
fn a_narrowed_pass_that_ran_fewer_tests_than_names_is_not_accepted() {
    let fx = unconfined(StageType::Standard, "./bin/pytest -q");
    assert!(short_pass_job(&fx));
}

fn unconfined_criteria(stage_type: StageType, commands: &[&str]) -> Fixture {
    let fx = Fixture::new(stage_type, 2);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.acceptance = commands
            .iter()
            .map(|command| AcceptanceCriterion::Simple((*command).into()))
            .collect();
        Ok(())
    })
    .expect("set the unconfined criteria");
    fx
}

fn write_stub(worktree: &Path, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let bin = worktree.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let stub = bin.join(name);
    fs::write(&stub, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
}

fn labels(outcomes: &[super::CriterionOutcome]) -> Vec<&str> {
    outcomes
        .iter()
        .map(|outcome| outcome.label.as_str())
        .collect()
}

/// The criterion labels of a full check of a v2 stage, whose last outcome is
/// the test-integrity gate, which must have passed.
fn acceptance_labels(outcomes: &[super::CriterionOutcome]) -> Vec<&str> {
    let (integrity, acceptance) = outcomes.split_last().expect("a full check has outcomes");
    assert_eq!(integrity.label, INTEGRITY_LABEL);
    assert!(integrity.passed, "{integrity:?}");
    labels(acceptance)
}

#[test]
#[serial]
fn outcomes_are_held_then_executed_then_narrowed_in_criterion_order() {
    let fx = unconfined_criteria(
        StageType::Standard,
        &[
            "true",
            "./bin/pytest suite_a.py",
            "test -f fixed",
            "./bin/pytest suite_b.py",
            "true",
        ],
    );
    let stub = "\
case \"$*\" in
  *suite_a.py::test_a*) sleep 0.2; echo '1 passed in 0.01s'; exit 0 ;;
  *suite_b.py::test_b*) echo '1 passed in 0.01s'; exit 0 ;;
  *suite_a.py*) echo 'FAILED suite_a.py::test_a - boom'; echo '1 failed in 0.01s'; exit 1 ;;
  *suite_b.py*) echo 'FAILED suite_b.py::test_b - boom'; echo '1 failed in 0.01s'; exit 1 ;;
esac";
    write_stub(&fx.worktree, "pytest", stub);

    let first = fx.record(JobKind::Check, JobState::Running);
    let first_res = run_job(&fx.work_dir, STAGE, &first.id).unwrap();
    assert!(!first_res.passed, "{first_res:?}");

    fs::write(fx.worktree.join("fixed"), "").unwrap();
    let second = fx.record(JobKind::Check, JobState::Running);
    let second_res = run_job(&fx.work_dir, STAGE, &second.id).unwrap();
    assert!(second_res.passed, "{second_res:?}");
    assert_eq!(
        acceptance_labels(&second_res.criteria),
        [
            "acceptance-0",
            "acceptance-4",
            "acceptance-2",
            "acceptance-1",
            "acceptance-3",
        ]
    );
}

#[test]
#[serial]
fn a_declined_rerun_is_recorded_after_the_narrowed_ones() {
    let fx = unconfined_criteria(
        StageType::Standard,
        &[
            "./bin/pytest suite_0.py",
            "./bin/pytest suite_1.py",
            "./bin/pytest suite_2.py",
        ],
    );
    let stub = "\
case \"$*\" in
  *suite_0.py::test_zero*) echo 'error'; exit 1 ;;
  *suite_1.py::test_one*) echo '1 passed in 0.01s'; exit 0 ;;
  *suite_2.py::test_two*) echo 'FAILED suite_2.py::test_two - still'; echo '1 failed in 0.01s'; exit 1 ;;
  *suite_0.py*) if [ -f fixed ]; then echo '1 passed in 0.01s'; exit 0; fi; echo 'FAILED suite_0.py::test_zero - boom'; echo '1 failed in 0.01s'; exit 1 ;;
  *suite_1.py*) echo 'FAILED suite_1.py::test_one - boom'; echo '1 failed in 0.01s'; exit 1 ;;
  *suite_2.py*) echo 'FAILED suite_2.py::test_two - boom'; echo '1 failed in 0.01s'; exit 1 ;;
esac";
    write_stub(&fx.worktree, "pytest", stub);

    let first = fx.record(JobKind::Check, JobState::Running);
    assert!(!run_job(&fx.work_dir, STAGE, &first.id).unwrap().passed);

    fs::write(fx.worktree.join("fixed"), "").unwrap();
    let second = fx.record(JobKind::Check, JobState::Running);
    let result = run_job(&fx.work_dir, STAGE, &second.id).unwrap();

    assert_eq!(
        acceptance_labels(&result.criteria),
        ["acceptance-1", "acceptance-2", "acceptance-0"]
    );
    assert!(result.criteria[0].passed, "{result:?}");
    assert!(!result.criteria[1].passed, "{result:?}");
    assert!(result.criteria[2].passed, "{result:?}");
    let facts = results::load_run_facts(&fx.work_dir, STAGE, &second.id)
        .unwrap()
        .unwrap();
    assert_eq!(facts.criteria[0].by_name, None);
    assert_eq!(facts.criteria[1].by_name, Some(1));
    assert_eq!(facts.criteria[2].by_name, Some(1));
}

fn integration_stubs(worktree: &Path, outside: &TempDir) {
    let lock = outside.path().join("lock");
    let marker = outside.path().join("marker");
    let guard = format!(
        "mkdir '{}' || exit 1; trap \"rmdir '{}'\" EXIT; sleep 0.05",
        lock.display(),
        lock.display()
    );
    let run0 = format!(
        "{guard}\nprintf '0\\n' >> '{}'\ntest -f fixed",
        marker.display()
    );
    write_stub(worktree, "run0", &run0);
    let pytest = format!(
        "{guard}\n\
case \"$*\" in\n\
  *suite_1.py::test_one*) printf '1-narrow\\n' >> '{}'; echo 'error'; exit 1 ;;\n\
  *suite_2.py::test_two*) printf '2\\n' >> '{}'; echo '1 passed in 0.01s'; exit 0 ;;\n\
  *suite_1.py*) printf '1\\n' >> '{}'; if [ -f fixed ]; then echo '1 passed in 0.01s'; exit 0; fi; echo 'FAILED suite_1.py::test_one - boom'; echo '1 failed in 0.01s'; exit 1 ;;\n\
  *suite_2.py*) printf '2-whole\\n' >> '{}'; echo 'FAILED suite_2.py::test_two - boom'; echo '1 failed in 0.01s'; exit 1 ;;\n\
esac",
        marker.display(),
        marker.display(),
        marker.display(),
        marker.display(),
    );
    write_stub(worktree, "pytest", &pytest);
}

#[test]
#[serial]
fn a_continued_integration_check_runs_in_criterion_order() {
    let outside = TempDir::new().expect("marker dir");
    let fx = unconfined_criteria(
        StageType::IntegrationVerify,
        &[
            "./bin/run0",
            "./bin/pytest suite_1.py",
            "./bin/pytest suite_2.py",
        ],
    );
    integration_stubs(&fx.worktree, &outside);

    let first = fx.record(JobKind::Check, JobState::Running);
    assert!(!run_job(&fx.work_dir, STAGE, &first.id).unwrap().passed);
    fs::write(outside.path().join("marker"), "").unwrap();

    fs::write(fx.worktree.join("fixed"), "").unwrap();
    let second = fx.record(JobKind::Check, JobState::Running);
    let result = run_job(&fx.work_dir, STAGE, &second.id).unwrap();

    assert!(result.passed, "{result:?}");
    assert_eq!(
        acceptance_labels(&result.criteria),
        ["acceptance-0", "acceptance-1", "acceptance-2"]
    );
    let seen: Vec<String> = fs::read_to_string(outside.path().join("marker"))
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(seen, ["0", "1-narrow", "1", "2"]);
}

fn open_for(fx: &Fixture, record: &JobRecord) -> super::child_results::GatePlan {
    let stage = fx.load_stage();
    let tree = JobTree::resolve(&stage, &fx.work_dir).unwrap();
    let config = CriteriaConfig::default().with_cache_policy(record.cache);
    let job = GateJob {
        work_dir: &fx.work_dir,
        stage: &stage,
        tree: &tree,
        record,
        config: &config,
        cache: record.cache,
    };
    open(&job).unwrap()
}

#[test]
#[serial]
fn a_continued_check_passes_its_class_to_the_contract_loop() {
    let fx = unconfined(StageType::Standard, "true");
    let first = fx.record(JobKind::Check, JobState::Running);
    assert!(run_job(&fx.work_dir, STAGE, &first.id).unwrap().passed);

    let second = fx.record(JobKind::Check, JobState::Running);
    let plan = open_for(&fx, &second);
    let hold = plan
        .contract_hold()
        .expect("recorded standard check has contract hold");
    assert_eq!(hold.class, RunClass::Continued);
    assert!(hold.results.is_some());
    assert_eq!(hold.job_id, second.id);
    drop(fx);

    let knowledge = unconfined(StageType::Knowledge, "test -f .gitignore");
    let k_record = knowledge.record(JobKind::Check, JobState::Running);
    let k_plan = open_for(&knowledge, &k_record);
    assert!(k_plan.contract_hold().is_none());
}

#[test]
fn a_proven_adapter_has_no_rerun_note() {
    let pytest = registry::by_name("pytest").expect("pytest adapter");
    assert_eq!(rerun_note(pytest), None);

    let rspec = registry::by_name("rspec").expect("rspec adapter");
    let note = rerun_note(rspec).expect("unproven adapter has a rerun note");
    assert_eq!(note.lines().count(), 1, "{note}");
    assert!(note.starts_with(UNPROVEN_RERUN_MARK), "{note}");
    assert!(note.contains("rspec"), "{note}");
    assert!(note.contains("loom check <stage-id> --rerun"), "{note}");
}

fn sample_result(success: bool) -> CriterionResult {
    CriterionResult::new(
        "bundle exec rspec".into(),
        success,
        if success {
            "1 example, 0 failures"
        } else {
            "1 example, 1 failure"
        }
        .into(),
        String::new(),
        Some(i32::from(!success)),
        Duration::from_millis(5),
        false,
    )
}

#[test]
#[serial]
fn the_note_is_the_second_line_of_a_narrowed_outcome() {
    let fx = Fixture::new(StageType::Standard, 2);
    let rspec = registry::by_name("rspec").expect("rspec adapter");
    let note = rerun_note(rspec).expect("rspec note");

    for success in [true, false] {
        let result = sample_result(success);
        let plain_rec = fx.record(JobKind::Check, JobState::Running);
        let plain = Progress::new(&fx.work_dir, STAGE, &plain_rec.id);
        plain.acceptance(0, &result, &[]);

        let noted_rec = fx.record(JobKind::Check, JobState::Running);
        let noted = Progress::new(&fx.work_dir, STAGE, &noted_rec.id);
        record_by_name(&noted, 0, &result, &[], Rerun::Whole, Some(&note));

        let plain_outcomes = plain.outcomes();
        let noted_outcomes = noted.outcomes();
        let plain_lines: Vec<&str> = plain_outcomes[0].summary.lines().collect();
        let noted_lines: Vec<&str> = noted_outcomes[0].summary.lines().collect();
        assert_eq!(noted_lines[0], plain_lines[0]);
        assert_eq!(noted_lines[1], note);
        assert_eq!(&noted_lines[2..], &plain_lines[1..]);
    }
}

const RSPEC_FAILED: &str = "\
Failures:

  1) Math adds
     Failure/Error: expect(1 + 1).to eq(3)

Finished in 0.01 seconds
1 example, 1 failure";

#[test]
#[serial]
fn a_failed_rerun_by_name_keeps_its_names_for_the_next_run() {
    let fx = unconfined(StageType::Standard, "./bin/rspec spec/math_spec.rb");
    write_stub(
        &fx.worktree,
        "rspec",
        &format!("cat <<'EOF'\n{RSPEC_FAILED}\nEOF\nexit 1"),
    );

    let first = fx.record(JobKind::Check, JobState::Running);
    assert!(!run_job(&fx.work_dir, STAGE, &first.id).unwrap().passed);

    fs::write(fx.worktree.join("edited.txt"), "1").unwrap();
    let second = fx.record(JobKind::Check, JobState::Running);
    let stage = fx.load_stage();
    let tree = JobTree::resolve(&stage, &fx.work_dir).unwrap();
    let config = CriteriaConfig::default().with_cache_policy(second.cache);
    let job = GateJob {
        work_dir: &fx.work_dir,
        stage: &stage,
        tree: &tree,
        record: &second,
        config: &config,
        cache: second.cache,
    };
    let progress = Arc::new(Progress::new(&fx.work_dir, STAGE, &second.id));
    let mut plan = open(&job).unwrap();
    assert_eq!(plan.plans, [CheckPlan::RunFailed(vec!["Math adds".into()])]);

    run(&mut plan, &job, &progress).unwrap();
    assert_eq!(progress.rerun(0), Rerun::Tests(vec!["Math adds".into()]));
    store(&plan, &job, &progress.outcomes(), &progress);

    fs::write(fx.worktree.join("edited.txt"), "2").unwrap();
    let third = fx.record(JobKind::Check, JobState::Running);
    let next_plan = open_for(&fx, &third);
    assert_eq!(next_plan.class, RunClass::Continued);
    assert_eq!(
        next_plan.plans,
        [CheckPlan::RunFailed(vec!["Math adds".into()])]
    );
}
