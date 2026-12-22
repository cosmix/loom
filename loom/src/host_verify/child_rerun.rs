//! What a failed criterion may rerun by test name, and that rerun. A name is
//! recorded only when running it again judges everything the run failed on:
//! the exit code is the only failed assertion, and the names account for every
//! failure. Anything else reruns the whole command.

use std::collections::BTreeSet;
use std::path::Path;

use super::super::child_progress::Progress;
use super::super::results::{self, Rerun};
use super::GateJob;
use crate::models::stage::{AcceptanceCriterion, Stage};
use crate::testrun::rerun::{narrowed_command, sole_runner_invocation, SoleInvocation};
use crate::testrun::{classify, RunOutcome, RunOutput, TestRunnerAdapter, UNPROVEN_RERUN_MARK};
use crate::verify::criteria::assertions::{self, AssertionSpec, Evaluation};
use crate::verify::criteria::{run_acceptance_with_config, CachePolicy, CriterionResult};

/// The rerun recorded for a whole run of `criterion`.
pub(in super::super) fn rerun_of_criterion(
    criterion: &AcceptanceCriterion,
    cwd: &Path,
    result: &CriterionResult,
) -> Rerun {
    let evaluation = evaluate(criterion, result);
    if evaluation.exit_code_matched || !output_assertions_held(&evaluation) {
        return Rerun::Whole;
    }
    rerun_of(criterion.command(), cwd, result)
}

/// The rerun the output of `command` alone allows, its assertions aside.
pub(in super::super) fn rerun_of(command: &str, cwd: &Path, result: &CriterionResult) -> Rerun {
    fn names(command: &str, cwd: &Path, result: &CriterionResult) -> Option<Vec<String>> {
        if result.success {
            return None;
        }
        let output = captured_output(result)?;
        let sole = sole_runner_invocation(command, cwd)?;
        if classify(&sole.adapter.parse(&output), output.exit_code) != RunOutcome::Failed {
            return None;
        }
        let names = sole.adapter.failed_tests(&output)?;
        accounted(&sole, &output, names)
    }
    names(command, cwd, result).map_or(Rerun::Whole, results::rerun_for)
}

/// `names` when they account for every failure of the run `sole` made.
fn accounted(
    sole: &SoleInvocation,
    output: &RunOutput<'_>,
    names: Vec<String>,
) -> Option<Vec<String>> {
    sole.adapter
        .names_every_failure(&sole.argv, output, &names)
        .then_some(names)
}

/// The judged outcome of a narrowed rerun by test name, returned without
/// recording so callers control outcome order.
pub(in super::super) struct ByName {
    pub result: CriterionResult,
    pub rerun: Rerun,
    pub count: u32,
    pub note: Option<String>,
}

/// Run `names` alone for criterion `index` and return the judged outcome;
/// `None` when that run cannot stand for the criterion, which then runs whole.
pub(in super::super) fn run_by_name(
    job: &GateJob<'_>,
    index: usize,
    names: &[String],
) -> Option<ByName> {
    let count = u32::try_from(names.len()).ok()?;
    let cwd = job.tree.paths.acceptance_dir.as_deref()?;
    let sole = sole_runner_invocation(job.stage.acceptance[index].command(), cwd)?;
    let expected = u64::try_from(sole.adapter.counted_tests(names)).ok()?;
    let narrowed = narrowed_command(&sole, cwd, names)?;
    let stage = narrowed_stage(job.stage, index, narrowed);
    let mut config = job.config.clone().with_only(Some(BTreeSet::from([index])));
    config.observer = None;
    config.live_output = None;
    config.cache = CachePolicy::Bypass;
    let acceptance = run_acceptance_with_config(&stage, Some(cwd), &config).ok()?;
    let [result] = acceptance.results() else {
        return None;
    };
    let output = captured_output(result)?;
    let summary = sole.adapter.parse(&output);
    let (result, rerun) = match classify(&summary, output.exit_code) {
        // A pass stands for the whole criterion only when the narrowed run
        // executed every name it was given; a smaller count means a stop or a
        // load failure hid tests.
        RunOutcome::Passed if result.success && summary.executed >= Some(expected) => {
            (result.clone(), Rerun::Whole)
        }
        RunOutcome::Failed => {
            let rerun = narrowed_rerun(&stage.acceptance[index], &sole, &output, result)?;
            let mut result = result.clone();
            result.success = false;
            (result, rerun)
        }
        _ => return None,
    };
    let note = rerun_note(sole.adapter);
    Some(ByName {
        result,
        rerun,
        count,
        note,
    })
}

fn narrowed_stage(stage: &Stage, index: usize, narrowed: String) -> Stage {
    let mut stage = stage.clone();
    match &mut stage.acceptance[index] {
        AcceptanceCriterion::Simple(command) => *command = narrowed,
        AcceptanceCriterion::Extended(check) => {
            check.command = narrowed;
            // The whole run held it, or no name was recorded.
            check.stdout_contains.clear();
        }
    }
    stage
}

/// The note carried on a narrowed rerun whose parser is unproven; `None` for
/// a proven adapter.
pub(in super::super) fn rerun_note(adapter: &dyn TestRunnerAdapter) -> Option<String> {
    (!adapter.failed_tests_proven()).then(|| {
        format!(
            "{UNPROVEN_RERUN_MARK}: {} names failed tests from its documented output only, \
             so these may not be the tests that failed; loom check <stage-id> --rerun runs \
             the whole command",
            adapter.name()
        )
    })
}

/// Record a narrowed rerun, passing its rerun names and any unproven-parser
/// note through to `progress`.
pub(in super::super) fn record_by_name(
    progress: &Progress,
    index: usize,
    result: &CriterionResult,
    setup: &[String],
    rerun: Rerun,
    note: Option<&str>,
) {
    match note {
        None => progress.acceptance_with_rerun(index, result, setup, rerun),
        Some(note) => progress.acceptance_noted(index, result, setup, rerun, note),
    }
}

/// The rerun a narrowed run that failed records, under the same rules as a
/// whole run; `None` when it names no test, so the criterion runs whole.
fn narrowed_rerun(
    narrowed: &AcceptanceCriterion,
    sole: &SoleInvocation,
    output: &RunOutput<'_>,
    result: &CriterionResult,
) -> Option<Rerun> {
    let names = sole
        .adapter
        .failed_tests(output)
        .filter(|names| !names.is_empty())?;
    let held = output_assertions_held(&evaluate(narrowed, result));
    let names = held.then(|| accounted(sole, output, names)).flatten();
    Some(names.map_or(Rerun::Whole, results::rerun_for))
}

fn evaluate(criterion: &AcceptanceCriterion, result: &CriterionResult) -> Evaluation {
    let spec = match criterion {
        AcceptanceCriterion::Simple(_) => AssertionSpec::default(),
        AcceptanceCriterion::Extended(check) => AssertionSpec {
            expected_exit: check.exit_code.unwrap_or(0),
            stdout_contains: &check.stdout_contains,
            stdout_not_contains: &check.stdout_not_contains,
            stderr_contains: &[],
            stderr_empty: check.stderr_empty == Some(true),
        },
    };
    assertions::evaluate(&spec, result)
}

/// Whether every assertion on the output streams held.
fn output_assertions_held(evaluation: &Evaluation) -> bool {
    evaluation
        .stdout_contains_matched
        .iter()
        .chain(&evaluation.stdout_not_contains_matched)
        .all(|held| *held)
        && evaluation.stderr_empty_matched != Some(false)
}

fn captured_output(result: &CriterionResult) -> Option<RunOutput<'_>> {
    (!result.timed_out && result.output_complete).then_some(RunOutput {
        stdout: &result.stdout,
        stderr: &result.stderr,
        exit_code: result.exit_code,
    })
}
