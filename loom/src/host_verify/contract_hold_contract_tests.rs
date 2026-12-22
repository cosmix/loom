//! Frozen contracts of stage check-concurrency on held contract tests: a
//! continued check reports a contract test that passed without running it
//! again, until its definition or the freeze changes or a newer run sees it
//! fail; a contracts check and a completion always execute it.
//!
//! Each contract is a shell command that appends a line to a marker file
//! outside the worktree, so the marker says how often it really ran. The
//! commands run unconfined (`command_confinement: inherit`); every test is
//! serial, because the fixture pins `HOME` (`CacheEnv`), which is process-wide.

use std::fs;
use std::path::PathBuf;

use serial_test::serial;
use tempfile::TempDir;

use super::child::run_job;
use super::results::{StageResults, RESULTS_FILE};
use super::tests_child_contracts::{Fixture, STAGE};
use super::tests_complete_support::git;
use super::{CriterionOutcome, JobResult, RunOrigin};
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::stage::CommandConfinement;
use crate::verify::contracts::completion;
use crate::verify::contracts::store::{load_freeze, write_freeze};
use crate::verify::contracts::test_support::{CONTRACT_CONTENT, CONTRACT_FILE};
use crate::verify::criteria::CachePolicy;

const CONTRACT: &str = "contract:a";

struct Held {
    fx: Fixture,
    outside: TempDir,
    /// The command of contract `a`.
    command: String,
}

impl Held {
    /// A frozen stage with one contract `a`, which runs the command `test`
    /// makes of the directory outside the worktree, and one criterion.
    fn new(test: impl Fn(&TempDir) -> String, criterion: &str) -> Self {
        let outside = TempDir::new().expect("marker dir");
        let command = test(&outside);
        let fx = Fixture::new(&[("a", &command)], &[criterion]);
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
            Ok(())
        })
        .expect("run the stage's commands unconfined");
        Self {
            fx,
            outside,
            command,
        }
    }

    /// Run a check of every criterion, or a contracts check.
    fn run(&self, contracts: bool) -> JobResult {
        let record = self.fx.job(contracts, &[]);
        let result = run_job(&self.fx.work_dir, STAGE, &record.id).expect("run_job");
        assert_eq!(result.error, None, "{result:?}");
        result
    }

    /// Every line contract `a` wrote so far.
    fn lines(&self) -> Vec<String> {
        fs::read_to_string(self.outside.path().join("marker"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn results_bytes(&self) -> Vec<u8> {
        let stage: PathBuf = self.fx.work_dir.join("verification").join(STAGE);
        fs::read(stage.join(RESULTS_FILE)).expect("read results.json")
    }

    fn results(&self) -> StageResults {
        serde_json::from_slice(&self.results_bytes()).expect("parse results.json")
    }

    /// Freeze the same file again, one hour later.
    fn refreeze(&self) {
        let mut record = load_freeze(&self.fx.work_dir, STAGE)
            .expect("read the freeze record")
            .expect("the stage is frozen");
        record.frozen_at += chrono::Duration::hours(1);
        // `write_freeze` refuses a stage that is already frozen.
        fs::remove_dir_all(self.fx.work_dir.join("contracts").join(STAGE))
            .expect("drop the old freeze");
        let files = [(CONTRACT_FILE.to_string(), CONTRACT_CONTENT.to_vec())];
        write_freeze(&self.fx.work_dir, &record, &files).expect("freeze again");
    }
}

/// `echo <word> >> <marker>`.
fn mark(word: &str, outside: &TempDir) -> String {
    format!("echo {word} >> {}", outside.path().join("marker").display())
}

fn contract(result: &JobResult) -> &CriterionOutcome {
    result
        .criteria
        .iter()
        .find(|outcome| outcome.label == CONTRACT)
        .unwrap_or_else(|| panic!("no outcome for {CONTRACT}: {result:?}"))
}

fn assert_held(result: &JobResult) {
    let outcome = contract(result);
    assert!(outcome.passed, "{outcome:?}");
    assert_eq!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
}

fn assert_executed(result: &JobResult, passed: bool) {
    let outcome = contract(result);
    assert_eq!(outcome.passed, passed, "{outcome:?}");
    assert_ne!(outcome.origin, Some(RunOrigin::Kept), "{outcome:?}");
}

/// A stage whose contract passed in a first check and was held in a second
/// one, on a worktree edited between them. Returns both results.
fn held_after_an_edit() -> (Held, JobResult, JobResult) {
    let held = Held::new(|outside| mark("a", outside), "test -f fixed");
    let first = held.run(false);
    assert_executed(&first, true);
    assert_eq!(held.lines(), ["a"], "the first check runs the contract");
    let recorded = held.results();
    assert!(
        recorded.checks.get(CONTRACT).is_some_and(|c| c.passed),
        "the pass is recorded: {recorded:?}"
    );

    fs::write(held.fx.worktree.join("fixed"), "").expect("edit the worktree");
    let second = held.run(false);
    (held, first, second)
}

/// Contract `a-continued-check-holds-a-passed-contract-test`.
#[test]
#[serial]
fn a_continued_check_holds_a_passed_contract_test() {
    let (held, first, second) = held_after_an_edit();

    assert_held(&second);
    let summary = &contract(&second).summary;
    assert!(
        summary.starts_with("  ✓ held: passed on "),
        "a held contract reads as a held criterion does: {summary}"
    );
    assert!(summary.ends_with(&held.command), "{summary}");
    assert!(
        summary.contains(&first.job_id),
        "the summary names the job that ran it: {summary}"
    );
    assert_eq!(held.lines(), ["a"], "a held contract runs no command");

    let before = held.results_bytes();
    let contracts = held.run(true);

    assert_executed(&contracts, true);
    assert_eq!(held.lines(), ["a", "a"], "a contracts check executes it");
    assert_eq!(
        held.results_bytes(),
        before,
        "a passing contracts check leaves the record alone"
    );
}

/// Contract `a-changed-definition-or-a-completion-executes-a-held-contract-test`.
#[test]
#[serial]
fn a_changed_definition_or_a_completion_executes_a_held_contract_test() {
    let (held, _, second) = held_after_an_edit();
    assert_held(&second);

    held.refreeze();
    assert_executed(&held.run(false), true);
    assert_eq!(held.lines(), ["a", "a"], "another freeze ends the hold");

    let changed = mark("b", &held.outside);
    update_stage(STAGE, &held.fx.work_dir, |stage| {
        stage.contracts[0].test = Some(changed);
        Ok(())
    })
    .expect("change the contract's test");
    assert_executed(&held.run(false), true);
    assert_eq!(
        held.lines(),
        ["a", "a", "b"],
        "another command ends the hold"
    );

    let worktree = &held.fx.worktree;
    git(worktree, &["add", "fixed", CONTRACT_FILE]);
    git(worktree, &["commit", "-q", "-m", "done"]);
    assert_held(&held.run(false));
    assert_eq!(held.lines().len(), 3, "the committed tree holds the pass");

    let stage = load_stage(STAGE, &held.fx.work_dir).expect("load the stage");
    let cache = Some(CachePolicy::Use);
    completion::check(&stage, &held.fx.work_dir, worktree, worktree, cache)
        .expect("the contracts pass at completion");
    assert_eq!(
        held.lines(),
        ["a", "a", "b", "b"],
        "a completion executes a contract the record holds"
    );
}

/// Contract `a-newer-contract-failure-ends-the-hold`.
#[test]
#[serial]
fn a_newer_contract_failure_ends_the_hold() {
    let command = |outside: &TempDir| {
        let state = outside.path().join("state");
        fs::write(&state, "ok\n").expect("write the outside state");
        format!("{}; grep -q ok {}", mark("a", outside), state.display())
    };
    let held = Held::new(command, "false");
    assert_executed(&held.run(false), true);
    let recorded = held.results();
    assert!(
        recorded.checks.get(CONTRACT).is_some_and(|c| c.passed),
        "the pass is recorded: {recorded:?}"
    );
    let criterion = recorded.checks.get("acceptance-0").cloned();
    assert!(criterion.is_some(), "the criterion is recorded");

    fs::write(held.outside.path().join("state"), "bad\n").expect("break the outside state");
    assert_executed(&held.run(true), false);

    let after = held.results();
    assert!(
        !after.checks.contains_key(CONTRACT),
        "a newer failure drops the recorded pass: {after:?}"
    );
    assert_eq!(
        after.checks.get("acceptance-0"),
        criterion.as_ref(),
        "the criterion's result stays as recorded"
    );
    let ran = held.lines().len();

    let third = held.run(false);

    assert_executed(&third, false);
    assert_eq!(
        held.lines().len(),
        ran + 1,
        "the next check runs the contract"
    );
}
