//! When a failed criterion may rerun by test name, and when an
//! integration-verify completion may hold a check, driven through the host job
//! (`child::run_job`). Each runner is a stub script under `bin/` that records
//! its argv outside the checkout and prints a recorded failure.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serial_test::serial;
use tempfile::TempDir;

use super::child::run_job;
use super::tests_complete_support::{git, Fixture, STAGE};
use super::{store, JobKind, JobResult, JobState, RunOrigin};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType, TruthCheck};

struct Stub {
    fx: Fixture,
    marks: TempDir,
}

fn set_criteria(fx: &Fixture, criteria: Vec<AcceptanceCriterion>) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.acceptance = criteria;
        Ok(())
    })
    .expect("set the criteria");
}

fn write(root: &Path, name: &str, content: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().expect("parent")).expect("create the directory");
    fs::write(path, content).expect("write a worktree file");
}

fn check(fx: &Fixture, kind: JobKind) -> JobResult {
    let record = fx.record(kind, JobState::Running);
    store::save_current(&fx.work_dir, &record).expect("save the record");
    run_job(&fx.work_dir, STAGE, &record.id).expect("run_job")
}

fn lines(marks: &TempDir) -> Vec<String> {
    fs::read_to_string(marks.path().join("marker"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

impl Stub {
    /// A stage whose one criterion is `criterion`, run by the stub `bin/<tool>`.
    /// The stub prints `narrowed` when its argv holds `selector`, else `whole`,
    /// and exits 1, or 0 when narrowed while `rec/passes` exists.
    fn new(
        tool: &str,
        criterion: AcceptanceCriterion,
        whole: &str,
        (selector, narrowed): (&str, &str),
    ) -> Self {
        let fx = Fixture::new(StageType::Standard, 2);
        let marks = TempDir::new().expect("marker dir");
        write(&fx.worktree, "rec/whole", whole);
        write(&fx.worktree, "rec/narrowed", narrowed);
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$0 $*\" >> '{}'\ncase \" $* \" in\n  *'{selector}'*) cat rec/narrowed; [ ! -f rec/passes ] || exit 0 ;;\n  *) cat rec/whole ;;\nesac\nexit 1\n",
            marks.path().join("marker").display(),
        );
        let name = format!("bin/{tool}");
        write(&fx.worktree, &name, &script);
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(fx.worktree.join(name), mode).expect("chmod the stub");
        set_criteria(&fx, vec![criterion]);
        Self { fx, marks }
    }

    /// The argv lines of two checks on the same tree.
    fn two_checks(&self) -> Vec<String> {
        for _ in 0..2 {
            let result = check(&self.fx, JobKind::Check);
            assert!(!result.passed, "{result:?}");
        }
        lines(&self.marks)
    }
}

const PYTEST: &str = "./bin/pytest -q";
const ONE_FAILED: &str = "FAILED test_x.py::test_a - boom\n1 failed in 0.01s\n";
const NEVER: (&str, &str) = ("test_a", "1 passed in 0.01s\n");

fn simple(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command.to_string())
}

fn expecting(contains: &[&str], not_contains: &[&str]) -> AcceptanceCriterion {
    let owned = |words: &[&str]| words.iter().map(|word| word.to_string()).collect();
    AcceptanceCriterion::Extended(TruthCheck {
        command: PYTEST.to_string(),
        stdout_contains: owned(contains),
        stdout_not_contains: owned(not_contains),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
        exclusive: false,
    })
}

#[test]
#[serial]
fn a_missing_stdout_pattern_beside_a_failed_test_reruns_the_whole_command() {
    let criterion = expecting(&["smoke-marker"], &[]);
    let stub = Stub::new("pytest", criterion, ONE_FAILED, NEVER);
    assert_eq!(stub.two_checks(), [PYTEST, PYTEST]);
}

#[test]
#[serial]
fn a_forbidden_stdout_pattern_beside_a_failed_test_reruns_the_whole_command() {
    let criterion = expecting(&[], &["DeprecationWarning"]);
    let whole = format!("DeprecationWarning: old\n{ONE_FAILED}");
    let stub = Stub::new("pytest", criterion, &whole, NEVER);
    assert_eq!(stub.two_checks(), [PYTEST, PYTEST]);
}

#[test]
#[serial]
fn a_pytest_id_with_a_space_in_its_parameter_is_rerun_with_the_others() {
    let whole = "FAILED test_x.py::test_a - boom\n\
        FAILED test_x.py::test_p[a - b] - boom\n2 failed in 0.01s\n";
    let stub = Stub::new("pytest", simple(PYTEST), whole, ("test_a", whole));
    assert_eq!(
        stub.two_checks(),
        [
            PYTEST,
            "./bin/pytest -q test_x.py::test_a test_x.py::test_p[a - b]"
        ]
    );
}

#[test]
#[serial]
fn a_pytest_id_the_reader_cannot_take_reruns_the_whole_command() {
    let whole = "FAILED test_x.py::test_a - boom\n\
        FAILED my guide.md::line 3 - boom\n2 failed in 0.01s\n";
    let stub = Stub::new("pytest", simple(PYTEST), whole, NEVER);
    assert_eq!(stub.two_checks(), [PYTEST, PYTEST]);
}

#[test]
#[serial]
fn a_plain_cargo_test_reruns_the_whole_command() {
    let command = "./bin/cargo test";
    let whole = "running 1 test\ntest tests::beta ... FAILED\n\n\
        test result: FAILED. 0 passed; 1 failed; 0 ignored;\n";
    let narrowed = "running 1 test\ntest tests::beta ... ok\n\n\
        test result: ok. 1 passed; 0 failed; 0 ignored;\n";
    let stub = Stub::new("cargo", simple(command), whole, ("--exact", narrowed));
    assert_eq!(stub.two_checks(), [command, command]);
}

#[test]
#[serial]
fn a_go_package_that_dies_without_a_named_failure_reruns_the_whole_command() {
    let command = "./bin/go test ./...";
    let whole = "--- FAIL: TestA (0.00s)\nFAIL\nFAIL\texample/a\t0.01s\n\
        exit status 3\nFAIL\texample/b\t0.01s\nFAIL\n";
    let stub = Stub::new("go", simple(command), whole, ("-run", "ok\texample/a\n"));
    assert_eq!(stub.two_checks(), [command, command]);
}

const GO_VERBOSE: &str = "./bin/go test ./... -v";

#[test]
#[serial]
fn a_go_package_that_exits_in_a_later_test_reruns_the_whole_command() {
    let whole = "=== RUN   TestA\n--- FAIL: TestA (0.00s)\n=== RUN   TestB\n\
        2026/01/02 10:00:00 cannot connect\nFAIL\texample/a\t0.01s\nFAIL\n";
    let narrowed = "=== RUN   TestA\n--- PASS: TestA (0.00s)\nPASS\nok  \texample/a\t0.01s\n";
    let stub = Stub::new("go", simple(GO_VERBOSE), whole, ("-run", narrowed));
    assert_eq!(stub.two_checks(), [GO_VERBOSE, GO_VERBOSE]);
}

#[test]
#[serial]
fn a_failed_go_subtest_passes_by_the_name_of_its_test() {
    let whole = "=== RUN   TestA\n=== RUN   TestA/one\n--- FAIL: TestA (0.00s)\n    \
        --- FAIL: TestA/one (0.00s)\nFAIL\nFAIL\texample/a\t0.01s\nFAIL\n";
    let narrowed = "=== RUN   TestA\n=== RUN   TestA/one\n--- PASS: TestA (0.00s)\n    \
        --- PASS: TestA/one (0.00s)\nPASS\nok  \texample/a\t0.01s\n";
    let stub = Stub::new("go", simple(GO_VERBOSE), whole, ("-run", narrowed));
    assert!(!check(&stub.fx, JobKind::Check).passed);
    write(&stub.fx.worktree, "rec/passes", "");
    let second = check(&stub.fx, JobKind::Check);
    assert!(second.passed, "{second:?}");
    let by_name = format!("{GO_VERBOSE} -run ^(TestA)$");
    assert_eq!(lines(&stub.marks), [GO_VERBOSE, by_name.as_str()]);
}

#[test]
#[serial]
fn a_failed_narrowed_run_that_leaves_a_failure_unnamed_reruns_the_whole_command() {
    let narrowed = "FAILED test_x.py::test_a - boom\n1 failed, 1 error in 0.01s\n";
    let stub = Stub::new("pytest", simple(PYTEST), ONE_FAILED, ("test_a", narrowed));
    stub.two_checks();
    check(&stub.fx, JobKind::Check);
    let by_name = "./bin/pytest -q test_x.py::test_a";
    assert_eq!(lines(&stub.marks), [PYTEST, by_name, PYTEST]);
}

/// A passed full check of two criteria on tree T, criterion 1 amended to
/// `amended` and checked on tree T2, the tree back at T, then the completion.
/// Each criterion appends its first argument to a marker outside the checkout.
fn completion_after_an_amendment(amended: &str) -> (Vec<String>, JobResult) {
    let fx = Fixture::new(StageType::IntegrationVerify, 2);
    let marks = TempDir::new().expect("marker dir");
    let marker = marks.path().join("marker");
    let script = format!(
        "printf '%s\\n' \"$1\" >> '{}'\nshift\n\"$@\"\n",
        marker.display()
    );
    write(&fx.worktree, "run.sh", &script);
    git(&fx.worktree, &["add", "run.sh"]);
    git(&fx.worktree, &["commit", "-q", "-m", "run.sh"]);
    let first = simple("sh run.sh c0 true");
    set_criteria(&fx, vec![first.clone(), simple("sh run.sh c1 true")]);
    assert!(check(&fx, JobKind::Check).passed);

    let second = simple(&format!("sh run.sh d1 {amended}"));
    set_criteria(&fx, vec![first, second]);
    write(&fx.worktree, "other.txt", "tree two\n");
    check(&fx, JobKind::Check);
    fs::remove_file(fx.worktree.join("other.txt")).expect("back to the first tree");

    let before = lines(&marks).len();
    fx.record_review(false);
    let result = check(&fx, JobKind::Complete);
    let mut ran = lines(&marks).split_off(before);
    ran.sort();
    (ran, result)
}

#[test]
#[serial]
fn a_completion_executes_every_criterion_after_one_failed_on_another_tree() {
    let (ran, result) = completion_after_an_amendment("test -f other.txt.fixed");
    assert_eq!(ran, ["c0", "d1"], "{result:?}");
}

#[test]
#[serial]
fn a_completion_executes_every_criterion_after_one_passed_on_another_tree() {
    let (ran, result) = completion_after_an_amendment("true");
    assert_eq!(ran, ["c0", "d1"], "{result:?}");
    let origins: Vec<_> = result
        .criteria
        .iter()
        .filter(|outcome| outcome.label.starts_with("acceptance-"))
        .map(|outcome| outcome.origin)
        .collect();
    assert_eq!(origins, [Some(RunOrigin::Ran); 2], "{result:?}");
}
