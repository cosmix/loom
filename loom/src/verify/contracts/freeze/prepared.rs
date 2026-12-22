//! A contract resolved for running: its adapter, run directory and command,
//! and the run itself.

use anyhow::Result;
use std::path::Path;

use super::{judge_run, CONTRACT_TIMEOUT, UNFINISHED_MARK, UNVERIFIED};
use crate::daemon::ContractRunReport;
use crate::models::stage::CommandConfinement;
use crate::plan::schema::ContractSpec;
use crate::stage_cache::StageCache;
use crate::testrun::{unresolved_package, RunOutput, RunSummary, TestRunnerAdapter};
use crate::verify::contracts::failed_builds::BuildKey;
use crate::verify::contracts::resolve_adapter;
use crate::verify::contracts::run_dir::{resolve_run, ContractRun};
use crate::verify::criteria::{
    run_spec_in_stage_network, CommandSpec, CriterionResult, NetworkAccess,
};

/// A contract resolved to its adapter and run directory, ready to run.
pub(crate) struct PreparedContract {
    adapter: Option<&'static dyn TestRunnerAdapter>,
    resolved: ContractRun,
}

impl PreparedContract {
    /// What two contracts share when running one repeats the other's build;
    /// `None` when no adapter applies, so nothing is known about what the
    /// command builds.
    pub(crate) fn build_key(&self) -> Option<BuildKey> {
        self.resolved.build_key()
    }

    /// The directory the contract runs from, relative to the root it was
    /// prepared in; `.` for the root.
    pub(crate) fn run_dir(&self) -> &str {
        &self.resolved.cwd
    }

    /// Whether a test-runner adapter builds the command; without one the
    /// contract's test runs as a shell command.
    pub(crate) fn has_adapter(&self) -> bool {
        self.adapter.is_some()
    }
}

/// Resolve where and how `contract` runs.
pub(crate) fn prepare_contract(
    worktree_root: &Path,
    working_dir: &Path,
    contract: &ContractSpec,
) -> Result<PreparedContract> {
    let adapter = resolve_adapter(contract, working_dir);
    let resolved = resolve_run(contract, adapter, worktree_root, working_dir, None)?;
    Ok(PreparedContract { adapter, resolved })
}

/// A contract's judged run and whether the adapter reads its output as the
/// compiler rejecting the code (`TestRunnerAdapter::compile_rejected`).
pub(crate) struct JudgedRun {
    pub judged: Result<ContractRunReport, String>,
    pub compile_failed: bool,
}

/// How a contract run is executed and judged. A confined run also uses `cache`,
/// its build caches, and has the `network` its stage grants
/// ([`crate::verify::criteria::stage_network`]).
pub(crate) struct RunRules<'a> {
    pub confinement: CommandConfinement,
    pub network: NetworkAccess,
    pub cache: Option<&'a StageCache>,
    pub build_failed_is_red: bool,
}

/// Run one contract resolved by [`prepare_contract`] from its run directory with
/// the criteria executor and judge the run. The outer `Err` means the command
/// could not be run at all; the inner one is a problem the agent must fix.
pub(crate) fn run_prepared(
    worktree_root: &Path,
    contract: &ContractSpec,
    prepared: &PreparedContract,
    rules: &RunRules<'_>,
    emit: fn(&str),
) -> Result<JudgedRun> {
    let adapter = prepared.adapter;
    let resolved = &prepared.resolved;
    emit(&format!(
        "Running contract `{}` in {}: {}",
        contract.id, resolved.cwd, resolved.command
    ));
    let run = run_spec_in_stage_network(
        &CommandSpec::shell(resolved.command.clone()),
        Some(worktree_root),
        Some(&resolved.dir),
        CONTRACT_TIMEOUT,
        rules.confinement,
        rules.network,
        rules.cache,
    )?;
    Ok(judge_prepared_result_at(
        contract,
        adapter,
        &run,
        Some(&resolved.cwd),
        emit,
        rules.build_failed_is_red,
    ))
}

/// [`judge_prepared_result_at`] for a run whose directory is not known.
#[cfg(test)]
pub(crate) fn judge_prepared_result(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    run: &CriterionResult,
    emit: fn(&str),
    build_failed_is_red: bool,
) -> JudgedRun {
    judge_prepared_result_at(contract, adapter, run, None, emit, build_failed_is_red)
}

/// Judges one prepared contract run: the report or a refusal, and whether the
/// compiler rejected the code. `run_dir` is the worktree-relative directory the
/// contract ran from, which a refusal of an unresolved package names.
pub(crate) fn judge_prepared_result_at(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    run: &CriterionResult,
    run_dir: Option<&str>,
    emit: fn(&str),
    build_failed_is_red: bool,
) -> JudgedRun {
    if let Some(refusal) = unfinished_run(contract, run) {
        return JudgedRun {
            judged: Err(refusal),
            compile_failed: false,
        };
    }
    let output = RunOutput {
        stdout: &run.stdout,
        stderr: &run.stderr,
        exit_code: run.exit_code,
    };
    let summary = adapter.map_or_else(RunSummary::default, |adapter| adapter.parse(&output));
    let compile_failed = adapter.is_some_and(|adapter| adapter.compile_rejected(&output));
    let no_test_ran = matches!(summary.executed, None | Some(0));
    let mut judged = judge_run(
        contract,
        adapter,
        summary,
        output.exit_code,
        Some((output.stdout, output.stderr)),
        compile_failed,
        build_failed_is_red,
    );
    let javascript = adapter.is_some_and(|adapter| adapter.language() == "javascript");
    if judged.is_ok() && javascript && no_test_ran && !compile_failed {
        judged = refuse_unresolved(&contract.id, &output, run_dir).map_or(judged, Err);
    }
    warn_if_unverified(contract, adapter, &judged, emit);
    JudgedRun {
        judged,
        compile_failed,
    }
}

/// The refusal for a run that cannot be judged at all: it timed out, or its
/// output was not captured whole.
fn unfinished_run(contract: &ContractSpec, run: &CriterionResult) -> Option<String> {
    if run.timed_out {
        return Some(format!(
            "contract `{}` {UNFINISHED_MARK} {} s",
            contract.id,
            CONTRACT_TIMEOUT.as_secs()
        ));
    }
    (!run.output_complete)
        .then(|| format!("contract `{}` output capture was incomplete", contract.id))
}

/// The refusal for a JavaScript red in which no test ran and a bare package did
/// not resolve: the run directory or the install is wrong, so the red says
/// nothing about the behaviour. `None` when the output reports no such package.
fn refuse_unresolved(id: &str, output: &RunOutput<'_>, run_dir: Option<&str>) -> Option<String> {
    let name = unresolved_package(output.stdout, output.stderr)?;
    let place = run_dir.map_or_else(String::new, |dir| format!(" in `{dir}`"));
    Some(format!(
        "contract `{id}`: the run could not resolve the package `{name}`{place}, so its red \
         proves the run directory or the install is wrong, not that the behaviour is missing: \
         run it from the package root (name it with --cwd) or install the dependencies. If \
         `{name}` is a project path alias for code the stage has yet to write, import it by a \
         relative path: a relative import that does not resolve is an accepted red"
    ))
}

/// Warn when the runner could not read the output and the contract was accepted
/// on its non-zero exit alone.
fn warn_if_unverified(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    judged: &Result<ContractRunReport, String>,
    emit: fn(&str),
) {
    if judged
        .as_ref()
        .is_ok_and(|report| report.outcome == UNVERIFIED)
    {
        let runner = adapter.map_or("no test-runner adapter", |adapter| adapter.name());
        emit(&format!(
            "warning: contract `{}`: {runner} could not read its output; accepted on its \
             non-zero exit alone",
            contract.id
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testrun::registry;
    use crate::verify::contracts::freeze::BUILD_FAILED;
    use crate::verify::contracts::freeze_red_contract_tests::{BASE_REFUSAL, BUILD_REJECTIONS};
    use crate::verify::contracts::test_support::contract;
    use std::time::Duration;

    #[test]
    fn incomplete_capture_cannot_be_a_frozen_failure_or_shared_build() {
        let contract = contract();
        let adapter = registry::by_name("cargo-test");
        for (stdout, stderr, exit) in [
            ("test result: FAILED. 0 passed; 1 failed", "", Some(101)),
            ("", "error: could not compile package", Some(101)),
            ("test result: ok. 1 passed; 0 failed", "", Some(0)),
        ] {
            let mut run = CriterionResult::new(
                "cargo test".to_string(),
                false,
                stdout.to_string(),
                stderr.to_string(),
                exit,
                Duration::ZERO,
                false,
            );
            run.output_complete = false;
            let result = judge_prepared_result(&contract, adapter, &run, |_| {}, true);
            assert!(result
                .judged
                .unwrap_err()
                .contains("output capture was incomplete"));
            assert!(!result.compile_failed);
        }
    }

    std::thread_local! {
        static EMITTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn record(line: &str) {
        EMITTED.with(|lines| lines.borrow_mut().push(line.to_string()));
    }

    fn judged_lines(
        contract: &ContractSpec,
        adapter: Option<&dyn TestRunnerAdapter>,
        run: &CriterionResult,
        build_failed_is_red: bool,
    ) -> (JudgedRun, Vec<String>) {
        EMITTED.with(|lines| lines.borrow_mut().clear());
        let judged = judge_prepared_result(contract, adapter, run, record, build_failed_is_red);
        (judged, EMITTED.with(|lines| lines.borrow().clone()))
    }

    #[test]
    fn a_build_stopped_before_the_compiler_is_refused_with_its_output() {
        let run = CriterionResult::new(
            "cargo test".to_string(),
            false,
            String::new(),
            "error: failed to run `rustc` to learn about target-specific information\n".to_string(),
            Some(101),
            Duration::ZERO,
            false,
        );
        let adapter = registry::by_name("cargo-test");
        let (judged, lines) = judged_lines(&contract(), adapter, &run, true);
        let message = judged.judged.unwrap_err();
        assert!(
            message.contains("before the compiler judged the code"),
            "{message}"
        );
        assert!(
            message.contains("failed to run `rustc` to learn about target-specific"),
            "{message}"
        );
        assert_eq!(message.lines().count(), 2, "the output is one quoted line");
        assert!(!judged.compile_failed);
        assert!(lines.is_empty(), "{lines:?}");
    }

    #[test]
    fn a_compile_rejection_is_not_warned() {
        for fixture in BUILD_REJECTIONS {
            let contract = fixture.contract();
            let adapter = Some(fixture.adapter());
            let run = fixture.run();

            let (judged, lines) = judged_lines(&contract, adapter, &run, true);
            assert!(judged.compile_failed);
            assert_eq!(judged.judged.unwrap().outcome, BUILD_FAILED);
            assert!(lines.is_empty(), "{lines:?}");

            let (judged, lines) = judged_lines(&contract, adapter, &run, false);
            assert!(judged.compile_failed);
            let message = judged.judged.unwrap_err();
            assert!(message.contains(BASE_REFUSAL), "{message}");
            assert!(lines.is_empty(), "{lines:?}");
        }
    }

    #[test]
    fn a_counted_failure_without_an_exit_code_is_refused() {
        let run = CriterionResult::new(
            "cargo test".to_string(),
            false,
            "running 1 test\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; \
             0 filtered out\n"
                .to_string(),
            String::new(),
            None,
            Duration::ZERO,
            false,
        );
        let adapter = registry::by_name("cargo-test");
        let judged = judge_prepared_result(&contract(), adapter, &run, |_| {}, true);
        let message = judged.judged.unwrap_err();
        assert!(message.contains("without an exit code"), "{message}");
    }
}
