//! Contracts of the stage's recorded results (`host_verify::results`), driven
//! through the host job (`child::run_job`). The stage's commands run unconfined
//! (`command_confinement: inherit`); every test is serial, because the fixture
//! pins `HOME` (`CacheEnv`), which is process-wide.
//!
//! Criterion `n` is `sh run.sh c<n> <check>`: the committed script appends its
//! first argument as one line to a marker file outside the checkout, so the
//! marker says which criteria really executed. The marker's path stays inside
//! the script: a command naming a path outside the checkout is never held.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serial_test::serial;
use tempfile::TempDir;

use super::child::run_job;
use super::results::{self, RunClass, RunFacts};
use super::tests_complete_support::{git, Fixture, STAGE};
use super::{store, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};
use crate::verify::criteria::CachePolicy;

const SIX: [&str; 6] = ["true", "true", "true", "test -f fixed", "true", "true"];

struct Marked {
    fx: Fixture,
    marks: TempDir,
}

impl Marked {
    /// A version 2 stage of `stage_type` whose criterion `n` writes `c<n>` to
    /// the marker, then runs `checks[n]`.
    fn new(stage_type: StageType, checks: &[&str]) -> Self {
        let fx = Fixture::new(stage_type, 2);
        let marks = TempDir::new().expect("marker dir");
        let script = format!(
            "printf '%s\\n' \"$1\" >> '{}'\nshift\n\"$@\"\n",
            marks.path().join("marker").display()
        );
        let marked = Self { fx, marks };
        marked.commit("run.sh", &script);
        let commands: Vec<String> = checks
            .iter()
            .enumerate()
            .map(|(n, check)| format!("sh run.sh c{n} {check}"))
            .collect();
        marked.set_commands(&commands);
        marked
    }

    fn set_commands(&self, commands: &[String]) {
        update_stage(STAGE, &self.fx.work_dir, |stage| {
            stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
            stage.acceptance = commands
                .iter()
                .map(|command| AcceptanceCriterion::Simple(command.clone()))
                .collect();
            Ok(())
        })
        .expect("set the acceptance criteria");
    }

    fn commit(&self, name: &str, content: &str) {
        self.write(name, content);
        git(&self.fx.worktree, &["add", name]);
        git(&self.fx.worktree, &["commit", "-q", "-m", name]);
    }

    /// Write an untracked file into the worktree: the tree digest moves.
    fn write(&self, name: &str, content: &str) {
        fs::write(self.fx.worktree.join(name), content).expect("write a worktree file");
    }

    /// A running job record of `kind` for the worktree as it stands.
    fn record(&self, kind: JobKind) -> JobRecord {
        self.fx.record(kind, JobState::Running)
    }

    /// Save `record` as the stage's current job and run it.
    fn run(&self, record: &JobRecord) -> JobResult {
        store::save_current(&self.fx.work_dir, record).expect("save the record");
        run_job(&self.fx.work_dir, STAGE, &record.id).expect("run_job")
    }

    fn check(&self) -> JobResult {
        self.run(&self.record(JobKind::Check))
    }

    /// Every line the criteria wrote so far, in order.
    fn lines(&self) -> Vec<String> {
        let marker = self.marks.path().join("marker");
        fs::read_to_string(marker)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The lines written after the first `from`, sorted.
    fn since(&self, from: usize) -> Vec<String> {
        let mut lines = self.lines().split_off(from);
        lines.sort();
        lines
    }

    fn facts(&self, record: &JobRecord) -> RunFacts {
        results::load_run_facts(&self.fx.work_dir, STAGE, &record.id)
            .expect("read run-facts.json")
            .expect("the job wrote run-facts.json")
    }
}

/// The outcome of acceptance criterion `index`.
fn acceptance(result: &JobResult, index: usize) -> &CriterionOutcome {
    let label = format!("acceptance-{index}");
    result
        .criteria
        .iter()
        .find(|outcome| outcome.label == label)
        .unwrap_or_else(|| panic!("no outcome for {label}: {result:?}"))
}

fn assert_held(result: &JobResult, indices: &[usize]) {
    for &index in indices {
        let outcome = acceptance(result, index);
        assert!(outcome.passed, "{outcome:?}");
        assert_eq!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
        assert_eq!(
            outcome.log, None,
            "a held result has no output: {outcome:?}"
        );
    }
}

fn assert_ran(result: &JobResult, indices: &[usize]) {
    for &index in indices {
        let outcome = acceptance(result, index);
        assert!(outcome.passed, "{outcome:?}");
        assert_eq!(outcome.origin, Some(RunOrigin::Ran), "{outcome:?}");
    }
}

/// The six-criterion stage after a first check in which criterion 3 failed.
fn six_after_a_failure() -> Marked {
    let marked = Marked::new(StageType::Standard, &SIX);
    let first = marked.check();
    assert!(!acceptance(&first, 3).passed, "{first:?}");
    assert_eq!(marked.lines().len(), 6, "{first:?}");
    marked.write("fixed", "");
    marked
}

#[test]
#[serial]
fn a_continued_run_executes_only_what_failed() {
    let marked = six_after_a_failure();

    let second = marked.check();

    assert_held(&second, &[0, 1, 2, 4, 5]);
    assert_ran(&second, &[3]);
    assert_eq!(marked.since(6), ["c3"], "{second:?}");
}

#[test]
#[serial]
fn held_results_survive_a_new_session() {
    let marked = six_after_a_failure();
    let mut record = marked.record(JobKind::Check);
    record.session_id = "session-b".to_string();

    let second = marked.run(&record);

    assert_held(&second, &[0, 1, 2, 4, 5]);
    assert_ran(&second, &[3]);
    assert_eq!(marked.since(6), ["c3"], "{second:?}");
}

/// One runner's case: the criterion's command, the stub's name under `bin/`,
/// the argument that marks a narrowed run, and the narrowed command line.
struct RunnerCase {
    fixtures: &'static str,
    stub: &'static str,
    command: &'static str,
    selector: &'static str,
    narrowed: &'static str,
}

const RUNNERS: [RunnerCase; 3] = [
    RunnerCase {
        fixtures: "pytest",
        stub: "pytest",
        command: "./bin/pytest test_fixture.py -q",
        selector: "test_fixture.py::test_beta_fails",
        narrowed: "./bin/pytest -q test_fixture.py::test_beta_fails",
    },
    RunnerCase {
        fixtures: "go-test",
        stub: "go",
        command: "./bin/go test ./... -count=1",
        selector: " -run ",
        narrowed: "./bin/go test ./... -count=1 -run ^(TestBetaFails)$",
    },
    RunnerCase {
        fixtures: "cargo-test",
        stub: "cargo",
        command: "./bin/cargo test --lib",
        selector: " --exact ",
        narrowed: "./bin/cargo test --lib -- --exact tests::beta_fails",
    },
];

/// The exit code a recorded run's `.meta` names.
fn recorded_exit(source: &Path, run: &str) -> i32 {
    let meta = fs::read_to_string(source.join(format!("{run}.meta"))).expect("read .meta");
    meta.lines()
        .find_map(|line| line.strip_prefix("exit: "))
        .and_then(|code| code.trim().parse().ok())
        .unwrap_or_else(|| panic!("no exit code in {run}.meta: {meta}"))
}

/// Copy the recorded run `run` of `case` into `rec/`; the shell lines that
/// replay it.
fn replay(marked: &Marked, case: &RunnerCase, run: &str) -> String {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/testrun/fixtures")
        .join(case.fixtures);
    let rec = marked.fx.worktree.join("rec");
    fs::create_dir_all(&rec).expect("create rec/");
    for stream in ["stdout", "stderr", "meta"] {
        let name = format!("{run}.{stream}");
        fs::copy(source.join(&name), rec.join(&name)).expect("copy a recorded run");
    }
    let rec = rec.display();
    let code = recorded_exit(&source, run);
    format!("cat '{rec}/{run}.stdout'; cat '{rec}/{run}.stderr' >&2; exit {code}")
}

/// A stage whose one criterion runs `case`'s stub; the stub fails as the
/// recorded failure does when `recorded`, else prints `error` and exits 1.
fn runner_stage(case: &RunnerCase, recorded: bool) -> Marked {
    let marked = Marked::new(StageType::Standard, &["true"]);
    let pass = replay(&marked, case, "one-pass");
    let fail = if recorded {
        replay(&marked, case, "one-fail")
    } else {
        "echo error; exit 1".to_string()
    };
    let stub = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$0 $*\" >> '{}'\ncase \" $* \" in\n  *'{}'*) {pass} ;;\nesac\n{fail}\n",
        marked.marks.path().join("marker").display(),
        case.selector,
    );
    fs::create_dir_all(marked.fx.worktree.join("bin")).expect("create bin/");
    let path = marked.fx.worktree.join("bin").join(case.stub);
    fs::write(&path, stub).expect("write the stub");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod the stub");
    git(&marked.fx.worktree, &["add", "bin", "rec"]);
    git(&marked.fx.worktree, &["commit", "-q", "-m", "stub"]);
    marked.set_commands(&[case.command.to_string()]);
    marked
}

/// A failing first check, an edit, a second check; the second check's
/// record, result and the stub's argv lines.
fn rerun_after_an_edit(case: &RunnerCase, recorded: bool) -> (Marked, JobRecord, JobResult) {
    let marked = runner_stage(case, recorded);
    let first = marked.check();
    assert!(!acceptance(&first, 0).passed, "{first:?}");
    assert_eq!(marked.lines(), [case.command], "{first:?}");
    marked.write("edited.txt", "edited\n");
    let record = marked.record(JobKind::Check);
    let second = marked.run(&record);
    (marked, record, second)
}

#[test]
#[serial]
fn failed_tests_rerun_by_name_in_any_language() {
    for case in &RUNNERS {
        let (marked, record, second) = rerun_after_an_edit(case, true);
        assert!(acceptance(&second, 0).passed, "{}: {second:?}", case.stub);
        assert_eq!(
            marked.lines(),
            [case.command, case.narrowed],
            "{}",
            case.stub
        );
        let facts = marked.facts(&record);
        let fact = facts
            .criteria
            .iter()
            .find(|fact| fact.label == "acceptance-0")
            .unwrap_or_else(|| panic!("no fact for acceptance-0: {facts:?}"));
        assert_eq!(fact.by_name, Some(1), "{}: {facts:?}", case.stub);

        let (marked, _, second) = rerun_after_an_edit(case, false);
        let lines = marked.lines();
        assert_eq!(
            lines,
            [case.command, case.command],
            "{}: {second:?}",
            case.stub
        );
    }
}

#[test]
#[serial]
fn integration_verify_confirms_once_on_its_last_tree() {
    let marked = Marked::new(
        StageType::IntegrationVerify,
        &["true", "test -f fixed", "true"],
    );
    let first = marked.check();
    assert!(!acceptance(&first, 1).passed, "{first:?}");
    marked.write("fixed", "");
    let second = marked.check();
    assert_ran(&second, &[1]);
    assert_eq!(marked.since(3), ["c1"], "{second:?}");
    git(&marked.fx.worktree, &["add", "-A"]);
    git(&marked.fx.worktree, &["commit", "-q", "-m", "fixed"]);

    marked.fx.record_review(false);
    let confirming = marked.run(&marked.record(JobKind::Complete));
    assert_ran(&confirming, &[0, 1, 2]);
    assert_eq!(marked.since(4), ["c0", "c1", "c2"], "{confirming:?}");

    marked.fx.record_review(false);
    let again = marked.run(&marked.record(JobKind::Complete));
    for index in 0..3 {
        let outcome = acceptance(&again, index);
        assert!(outcome.passed, "{outcome:?}");
        assert_eq!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
    }
    assert_eq!(marked.lines().len(), 7, "{again:?}");
}

/// A two-criterion stage after a first check that passed both.
fn two_passed() -> Marked {
    let marked = Marked::new(StageType::Standard, &["true", "true"]);
    let first = marked.check();
    assert_ran(&first, &[0, 1]);
    assert_eq!(marked.since(0), ["c0", "c1"], "{first:?}");
    marked
}

#[test]
#[serial]
fn a_moved_base_or_amended_check_drops_its_result() {
    let amended = two_passed();
    amended.set_commands(&[
        "sh run.sh d0 true".to_string(),
        "sh run.sh c1 true".to_string(),
    ]);
    amended.write("edited.txt", "edited\n");
    let result = amended.check();
    assert_eq!(amended.since(2), ["d0"], "{result:?}");
    assert_held(&result, &[1]);

    let moved = two_passed();
    git(
        &moved.fx.repo,
        &["commit", "-q", "--allow-empty", "-m", "target moved"],
    );
    git(&moved.fx.worktree, &["merge", "-q", "--no-edit", "main"]);
    let result = moved.check();
    assert_eq!(moved.since(2), ["c0", "c1"], "{result:?}");
    assert_ran(&result, &[0, 1]);

    let retried = two_passed();
    results::forget(&retried.fx.work_dir, STAGE).expect("forget the results");
    retried.write("edited.txt", "edited\n");
    let result = retried.check();
    assert_eq!(retried.since(2), ["c0", "c1"], "{result:?}");
    assert_ran(&result, &[0, 1]);
}

#[test]
#[serial]
fn a_forced_run_executes_every_check() {
    let marked = Marked::new(StageType::Standard, &SIX);
    marked.write("fixed", "");
    let first = marked.check();
    assert_ran(&first, &[0, 1, 2, 3, 4, 5]);
    let mut forced = marked.record(JobKind::Check);
    forced.cache = CachePolicy::Refresh;

    let result = marked.run(&forced);

    assert_ran(&result, &[0, 1, 2, 3, 4, 5]);
    assert_eq!(marked.lines().len(), 12, "{result:?}");
    let facts = marked.facts(&forced);
    assert_eq!(facts.class, RunClass::Forced, "{facts:?}");
    let held: Vec<bool> = facts
        .criteria
        .iter()
        .filter(|fact| fact.label.starts_with("acceptance-"))
        .map(|fact| fact.held_pass)
        .collect();
    assert_eq!(held, [true; 6], "{facts:?}");

    let mut selected = marked.record(JobKind::Check);
    selected.criteria = Some(vec![2]);
    let result = marked.run(&selected);
    let outcome = acceptance(&result, 2);
    assert!(outcome.passed, "{outcome:?}");
    assert_eq!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
    assert_eq!(marked.lines().len(), 12, "{result:?}");
}
