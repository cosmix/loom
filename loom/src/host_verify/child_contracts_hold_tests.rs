//! Tests for the contracts a check holds (`child_contracts_hold`): each
//! contract is a shell command that writes a line to a file outside the
//! worktree when it runs. The commands run unconfined; every test is serial,
//! because its fixture pins `HOME` (`CacheEnv`), which is process-wide.

use std::fs;
use std::path::PathBuf;

use serial_test::serial;
use tempfile::TempDir;

use super::super::child::{run_job, JobTree, Progress};
use super::super::results::{self, ExecutedCheck, RunClass, StageResults, TreeRef, RESULTS_FILE};
use super::super::tests_child_contracts::{Fixture, STAGE};
use super::super::tests_complete_support::git;
use super::super::{store, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use super::{run_full, ContractHold};
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::stage::{CommandConfinement, Stage};
use crate::verify::contracts::changes::stage_base;
use crate::verify::contracts::test_support::CONTRACT_FILE;
use crate::verify::criteria::CachePolicy;

const CONTRACT: &str = "contract:a";

struct Gate {
    fx: Fixture,
    outside: TempDir,
}

impl Gate {
    /// A frozen stage of one passing criterion whose contracts are `a`, which
    /// passes while `state` outside the worktree holds `ok`, and `others`.
    fn new(others: &[(&str, &str)]) -> Self {
        let outside = TempDir::new().unwrap();
        fs::write(outside.path().join("state"), "ok\n").unwrap();
        let dir = outside.path().display();
        let command = format!("echo a >> {dir}/marker; grep -q ok {dir}/state");
        let mut contracts = vec![("a", command.as_str())];
        contracts.extend_from_slice(others);
        let fx = Fixture::new(&contracts, &["true"]);
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
            Ok(())
        })
        .unwrap();
        Self { fx, outside }
    }

    fn break_a(&self) {
        fs::write(self.outside.path().join("state"), "bad\n").unwrap();
    }

    /// How often contract `a` ran.
    fn runs(&self) -> usize {
        fs::read_to_string(self.outside.path().join("marker"))
            .map_or(0, |text| text.lines().count())
    }

    fn stage_and_tree(&self) -> (Stage, JobTree) {
        let stage = load_stage(STAGE, &self.fx.work_dir).unwrap();
        let tree = JobTree::resolve(&stage, &self.fx.work_dir).unwrap();
        (stage, tree)
    }

    /// The contracts of a full check of `class` over the stage's record.
    fn full(&self, class: RunClass) -> (JobRecord, Vec<CriterionOutcome>, Vec<ExecutedCheck>) {
        let (stage, tree) = self.stage_and_tree();
        let record = self.fx.job(false, &[]);
        let results = self.results();
        let hold = ContractHold {
            results: results.as_ref(),
            class,
            job_id: &record.id,
        };
        let work_dir = &self.fx.work_dir;
        let progress = Progress::new(work_dir, STAGE, &record.id);
        let hold = Some(&hold);
        let executed = run_full(&stage, &tree, work_dir, &record, None, &progress, hold).unwrap();
        (record, progress.take_outcomes(), executed)
    }

    fn base(&self) -> String {
        stage_base(&self.stage_and_tree().1.git, &self.fx.work_dir).unwrap()
    }

    fn results(&self) -> Option<StageResults> {
        results::load(&self.fx.work_dir, STAGE, &self.base()).unwrap()
    }

    /// Run every contract and record what each did, beside the results a
    /// check of the criterion left.
    fn record_contracts(&self) -> StageResults {
        let checked = self.job(&self.fx.job(false, &[]));
        assert_eq!(checked.error, None);
        let (record, _, executed) = self.full(RunClass::First);
        let tree = TreeRef {
            head: record.head.clone(),
            tree_digest: record.tree_digest.clone(),
        };
        let base = self.base();
        let work_dir = &self.fx.work_dir;
        results::record(work_dir, STAGE, &record.id, &base, &tree, &executed, false).unwrap();
        let recorded = self.results().expect("a record");
        assert!(recorded.checks[CONTRACT].passed, "{recorded:?}");
        assert!(recorded.checks.contains_key("acceptance-0"));
        recorded
    }

    fn job(&self, record: &JobRecord) -> JobResult {
        run_job(&self.fx.work_dir, STAGE, &record.id).unwrap()
    }

    fn results_file(&self) -> PathBuf {
        let stage = self.fx.work_dir.join("verification").join(STAGE);
        stage.join(RESULTS_FILE)
    }

    /// Give the stage an `after_stage` check, which a completion runs after
    /// its contracts, that ends `job` as the daemon's deadline does.
    fn end_after_contracts(&self, job: &JobRecord) {
        let ended = self.outside.path().join("ended.json");
        let record = JobRecord {
            state: JobState::Failed,
            ..job.clone()
        };
        fs::write(&ended, serde_json::to_vec(&record).unwrap()).unwrap();
        let current = store::stage_dir(&self.fx.work_dir, STAGE).unwrap();
        let command = format!(
            "cp {} {}",
            ended.display(),
            current.join("current.json").display()
        );
        let plan = self.fx.work_dir.join("PLAN-contracts.md");
        let after_stage = format!(
            "      after_stage:\n        - command: \"{command}\"\n          description: \"ends the job\"\n      acceptance:\n"
        );
        let text = fs::read_to_string(&plan).unwrap();
        fs::write(&plan, text.replace("      acceptance:\n", &after_stage)).unwrap();
    }
}

/// `results` without its `dropped` checks.
fn without(mut results: StageResults, dropped: &[&str]) -> StageResults {
    results
        .checks
        .retain(|label, _| !dropped.contains(&label.as_str()));
    results
}

fn outcome<'a>(result: &'a JobResult, label: &str) -> &'a CriterionOutcome {
    let mut outcomes = result.criteria.iter();
    outcomes
        .find(|outcome| outcome.label == label)
        .unwrap_or_else(|| panic!("no {label}: {result:?}"))
}

#[test]
#[serial]
fn a_continued_check_holds_a_passed_contract_and_returns_no_executed_check_for_it() {
    let gate = Gate::new(&[("b", "false")]);
    gate.record_contracts();
    let ran = gate.runs();

    let (_, outcomes, executed) = gate.full(RunClass::Continued);

    assert_eq!(gate.runs(), ran, "a held contract runs no command");
    let seen: Vec<_> = outcomes
        .iter()
        .map(|o| (o.label.as_str(), o.passed, o.origin))
        .collect();
    assert_eq!(
        seen,
        [
            (CONTRACT, true, Some(RunOrigin::Kept)),
            ("contract:b", false, None)
        ]
    );
    let labels: Vec<_> = executed.iter().map(|e| e.key.label.as_str()).collect();
    assert_eq!(labels, ["contract:b"], "only the failed contract ran");
}

#[test]
#[serial]
fn a_first_or_forced_check_executes_every_contract() {
    let gate = Gate::new(&[]);
    gate.record_contracts();
    for class in [RunClass::First, RunClass::Forced, RunClass::Confirming] {
        let ran = gate.runs();

        let (record, outcomes, executed) = gate.full(class);

        assert_eq!(gate.runs(), ran + 1, "{class:?}");
        assert_eq!(outcomes[0].origin, None, "{class:?}");
        assert_eq!(executed.len(), 1, "{class:?}");
        assert!(executed[0].passed && executed[0].key.holdable);
        assert_eq!(executed[0].job_id, record.id);
    }
}

#[test]
#[serial]
fn a_run_of_every_contract_that_dies_partway_leaves_no_recorded_pass() {
    for class in [RunClass::Forced, RunClass::Confirming] {
        let gate = Gate::new(&[("b", "true")]);
        let recorded = gate.record_contracts();
        gate.break_a();
        // Past the argument limit of Linux (128 KiB each) and of macOS (1 MiB in
        // all): `b` cannot be spawned.
        update_stage(STAGE, &gate.fx.work_dir, |stage| {
            stage.contracts[1].test = Some(format!("true #{}", "x".repeat(2 * 1024 * 1024)));
            Ok(())
        })
        .unwrap();
        let (stage, tree) = gate.stage_and_tree();
        let record = gate.fx.job(false, &[]);
        let hold = ContractHold {
            results: Some(&recorded),
            class,
            job_id: &record.id,
        };
        let work_dir = &gate.fx.work_dir;
        let progress = Progress::new(work_dir, STAGE, &record.id);

        let run = run_full(
            &stage,
            &tree,
            work_dir,
            &record,
            None,
            &progress,
            Some(&hold),
        );

        let error = format!("{:#}", run.expect_err("`b` cannot run"));
        assert!(error.contains("contract 'b'"), "{class:?}: {error}");
        let expected = without(recorded, &[CONTRACT, "contract:b"]);
        assert_eq!(gate.results(), Some(expected), "{class:?}");
    }
}

#[test]
#[serial]
fn a_pass_beside_a_changed_frozen_file_is_not_holdable() {
    let gate = Gate::new(&[]);
    fs::write(gate.fx.worktree.join(CONTRACT_FILE), "changed\n").unwrap();

    let (_, outcomes, executed) = gate.full(RunClass::First);

    assert_eq!(outcomes[0].label, "frozen-files");
    assert!(executed[0].passed, "{executed:?}");
    assert!(
        !executed[0].key.holdable,
        "it ran on content the freeze does not hold: {executed:?}"
    );
}

#[test]
#[serial]
fn a_failed_completion_drops_every_held_contract() {
    let gate = Gate::new(&[("b", "true")]);
    let worktree = &gate.fx.worktree;
    git(worktree, &["add", CONTRACT_FILE]);
    git(worktree, &["commit", "-q", "-m", "done"]);
    let recorded = gate.record_contracts();
    assert!(recorded.checks["contract:b"].passed);
    gate.break_a();
    let completion = JobRecord {
        kind: JobKind::Complete,
        ..gate.fx.job(false, &[])
    };
    store::save_current(&gate.fx.work_dir, &completion).unwrap();

    let result = gate.job(&completion);

    assert!(!outcome(&result, "contracts").passed, "{result:?}");
    let expected = without(recorded, &[CONTRACT, "contract:b"]);
    assert_eq!(gate.results(), Some(expected));
}

#[test]
#[serial]
fn a_failing_contracts_check_drops_only_what_failed() {
    let gate = Gate::new(&[("b", "true")]);
    let recorded = gate.record_contracts();
    gate.break_a();

    let result = gate.job(&gate.fx.job(true, &[]));

    assert!(!outcome(&result, CONTRACT).passed, "{result:?}");
    assert_eq!(gate.results(), Some(without(recorded, &[CONTRACT])));
}

#[test]
#[serial]
fn a_contract_failing_while_the_tree_changes_ends_the_hold() {
    // `b` changes the tree while `edit-now` is there.
    let gate = Gate::new(&[("b", "test ! -e edit-now || echo x >> edited")]);
    gate.record_contracts();
    gate.break_a();
    let trigger = gate.fx.worktree.join("edit-now");
    fs::write(&trigger, "").unwrap();
    let forced = JobRecord {
        cache: CachePolicy::Refresh,
        ..gate.fx.job(false, &[])
    };
    store::save_current(&gate.fx.work_dir, &forced).unwrap();
    let failed = gate.job(&forced);
    assert!(!outcome(&failed, CONTRACT).passed, "{failed:?}");
    let error = failed.error.as_deref().unwrap_or_default();
    assert!(error.contains("worktree changed"), "{failed:?}");
    fs::remove_file(trigger).unwrap();
    let ran = gate.runs();

    let next = gate.job(&gate.fx.job(false, &[]));

    assert!(!outcome(&next, CONTRACT).passed, "{next:?}");
    assert_eq!(gate.runs(), ran + 1, "the next check runs the contract");
}

#[test]
#[serial]
fn a_completion_ended_after_its_contracts_failed_ends_the_hold() {
    let gate = Gate::new(&[]);
    let worktree = &gate.fx.worktree;
    git(worktree, &["add", CONTRACT_FILE]);
    git(worktree, &["commit", "-q", "-m", "done"]);
    gate.record_contracts();
    gate.break_a();
    let completion = JobRecord {
        kind: JobKind::Complete,
        ..gate.fx.job(false, &[])
    };
    store::save_current(&gate.fx.work_dir, &completion).unwrap();
    gate.end_after_contracts(&completion);

    let ended = gate.job(&completion);

    assert!(!outcome(&ended, "contracts").passed, "{ended:?}");
    assert!(outcome(&ended, "after-stage").passed, "{ended:?}");
    let ran = gate.runs();
    let next = gate.job(&gate.fx.job(false, &[]));
    assert!(!outcome(&next, CONTRACT).passed, "{next:?}");
    assert_eq!(gate.runs(), ran + 1, "the next check runs the contract");
}

#[test]
#[serial]
fn a_contracts_job_without_a_record_writes_none() {
    let gate = Gate::new(&[]);
    gate.break_a();

    let result = gate.job(&gate.fx.job(true, &[]));

    assert!(!outcome(&result, CONTRACT).passed, "{result:?}");
    assert!(!gate.results_file().exists());
}

#[test]
#[serial]
fn a_failing_trial_drops_nothing() {
    let gate = Gate::new(&[("reads", &format!("grep -q rejects_x {CONTRACT_FILE}"))]);
    let recorded = gate.record_contracts();
    assert!(recorded.checks["contract:reads"].passed);
    let before = fs::read(gate.results_file()).unwrap();

    let result = gate.job(&gate.fx.job(true, &[(CONTRACT_FILE, "other\n")]));

    assert!(!outcome(&result, "contract:reads").passed, "{result:?}");
    assert_eq!(fs::read(gate.results_file()).unwrap(), before);
}

#[test]
#[serial]
fn a_held_contract_and_a_held_criterion_print_the_same_shape() {
    let gate = Gate::new(&[]);
    let first = gate.job(&gate.fx.job(false, &[]));
    assert!(first.criteria.iter().all(|o| o.passed), "{first:?}");

    let second = gate.job(&gate.fx.job(false, &[]));

    let shape = |label: &str, command: &str| {
        let held = outcome(&second, label);
        assert_eq!(held.origin, Some(RunOrigin::Kept), "{held:?}");
        let prefix = held.summary.strip_suffix(command);
        format!("{}<command>", prefix.expect("the command ends the summary"))
    };
    let (stage, _) = gate.stage_and_tree();
    let contract = stage.contracts[0].test.as_deref().unwrap();
    let criterion = shape("acceptance-0", stage.acceptance[0].command());
    assert!(criterion.contains(&first.job_id), "{criterion}");
    assert_eq!(shape(CONTRACT, contract), criterion);
}

#[path = "child_contracts_hold_interrupted_tests.rs"]
mod interrupted;
