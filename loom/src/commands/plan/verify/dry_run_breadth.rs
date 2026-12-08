//! The dry run's breadth check: how much of the whole suite each standard
//! stage's acceptance command executes. A token rule cannot tell that
//! `cargo test --lib` or a list of directories is most of a suite across every
//! runner; the count of executed tests can.
//!
//! A standard-stage run is compared only with an integration-verify
//! whole-suite run of the same runner in the same directory. A run without a
//! known count is not compared.

use std::path::{Path, PathBuf};

use crate::commands::plan::verify::dry_run::DryCommand;
use crate::models::stage::StageType;
use crate::testrun::recognize::{has_flag, located_invocations, split_double_dash};
use crate::testrun::{registry, RunOutput, TestRunnerAdapter};
use crate::verify::criteria::CriterionResult;

/// The share of a whole suite, in percent, at which a standard stage's run is
/// reported.
pub(super) const BROAD_SHARE_PERCENT: u64 = 50;
/// The smallest suite a run is compared with.
pub(super) const MIN_SUITE_TESTS: u64 = 200;

/// One acceptance command the dry run executed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TestRun {
    pub stage_id: String,
    pub stage_type: StageType,
    /// Zero-based acceptance index.
    pub index: usize,
    /// Adapter name, `TestRunnerAdapter::name()`.
    pub adapter: &'static str,
    /// Directory the runner ran in: the directory of its argv after every `cd`
    /// (package scripts included), and for cargo the parent of
    /// `--manifest-path`.
    pub dir: PathBuf,
    /// Whether the adapter reads the command as a whole-suite run.
    pub full: bool,
    /// Tests executed, when the output carried a count.
    pub executed: Option<u64>,
}

/// One warning per standard-stage run that executed at least
/// `BROAD_SHARE_PERCENT` of a whole-suite integration-verify run of the same
/// adapter and directory holding at least `MIN_SUITE_TESTS` tests.
pub(super) fn broad_runs(runs: &[TestRun]) -> Vec<String> {
    runs.iter()
        .filter(|run| run.stage_type == StageType::Standard)
        .filter_map(|run| broad_warning(run, runs))
        .collect()
}

fn broad_warning(run: &TestRun, runs: &[TestRun]) -> Option<String> {
    let executed = run.executed?;
    let suite = suite_size(run, runs)?;
    let broad = suite >= MIN_SUITE_TESTS
        && executed.saturating_mul(100) >= suite.saturating_mul(BROAD_SHARE_PERCENT);
    broad.then(|| {
        format!(
            "dry run: stage `{}` acceptance #{} ran {executed} of the {suite} tests of the whole \
             suite ({}); narrow it to the stage's own code, the whole suite runs in \
             integration-verify",
            run.stage_id,
            run.index + 1,
            run.adapter
        )
    })
}

/// The tests of the largest whole-suite integration-verify run `run` can be
/// compared with.
fn suite_size(run: &TestRun, runs: &[TestRun]) -> Option<u64> {
    runs.iter()
        .filter(|other| other.stage_type == StageType::IntegrationVerify && other.full)
        .filter(|other| other.adapter == run.adapter && other.dir == run.dir)
        .filter_map(|other| other.executed)
        .max()
}

/// What `result` says about the test run of an acceptance command. `None` for
/// another field, a command no adapter recognises, and a command whose count
/// cannot be attributed to one suite: two invocations of the runner, or a
/// named runner configuration file.
pub(super) fn observe(
    command: &DryCommand,
    stage_type: StageType,
    result: &CriterionResult,
) -> Option<TestRun> {
    if command.field != "acceptance" {
        return None;
    }
    let adapter = registry::recognize(&command.command, &command.dir)?;
    let (dir, argv) = sole_invocation(adapter, &command.command, &command.dir)?;
    if names_config(adapter, &argv) {
        return None;
    }
    Some(TestRun {
        stage_id: command.stage_id.clone(),
        stage_type,
        index: command.index,
        adapter: adapter.name(),
        dir: suite_dir(adapter, &argv, dir),
        full: is_whole_suite(adapter, &argv),
        executed: counted(adapter, stage_type, result),
    })
}

/// The one argv of `command` that runs `adapter`'s runner, with its directory.
fn sole_invocation(
    adapter: &dyn TestRunnerAdapter,
    command: &str,
    cwd: &Path,
) -> Option<(PathBuf, Vec<String>)> {
    let mut mine = located_invocations(command, cwd)
        .into_iter()
        .filter(|(_, argv)| adapter.recognizes(argv));
    let first = mine.next()?;
    mine.next().is_none().then_some(first)
}

fn is_cargo(adapter: &dyn TestRunnerAdapter) -> bool {
    matches!(adapter.name(), "cargo-test" | "cargo-nextest")
}

/// Whether `argv` names a runner configuration file, which selects a suite of
/// its own. `-c` is not read for cargo.
fn names_config(adapter: &dyn TestRunnerAdapter, argv: &[String]) -> bool {
    has_flag(argv, "--config")
        || has_flag(argv, "--config-file")
        || (!is_cargo(adapter) && has_flag(argv, "-c"))
}

/// `is_full_run`, except that a run that only builds, or one cargo scopes to a
/// package, is not the whole suite.
fn is_whole_suite(adapter: &dyn TestRunnerAdapter, argv: &[String]) -> bool {
    let (options, _) = split_double_dash(argv);
    let attached = |word: &String| word.starts_with("-p") && !word.starts_with("--");
    let scoped = adapter.language() == "rust"
        && (has_flag(options, "--package") || options.iter().any(attached));
    !has_flag(argv, "--no-run") && !scoped && adapter.is_full_run(argv)
}

/// `dir`, moved for cargo to the directory of the manifest `argv` names.
fn suite_dir(adapter: &dyn TestRunnerAdapter, argv: &[String], dir: PathBuf) -> PathBuf {
    if !is_cargo(adapter) {
        return dir;
    }
    match manifest_path(argv).and_then(|manifest| Path::new(manifest).parent()) {
        Some(parent) => dir.join(parent),
        None => dir,
    }
}

fn manifest_path(argv: &[String]) -> Option<&str> {
    let (options, _) = split_double_dash(argv);
    let mut words = options.iter();
    while let Some(word) = words.next() {
        if word == "--manifest-path" {
            return words.next().map(String::as_str);
        }
        if let Some(manifest) = word.strip_prefix("--manifest-path=") {
            return Some(manifest);
        }
    }
    None
}

/// The tests `result` executed, when its output is whole. A red or aborted
/// integration-verify run undercounts the suite, so it has no count; an
/// undercount of a standard run can only hide a warning.
fn counted(
    adapter: &dyn TestRunnerAdapter,
    stage_type: StageType,
    result: &CriterionResult,
) -> Option<u64> {
    let red_suite = stage_type == StageType::IntegrationVerify && !result.success;
    if result.timed_out || !result.output_complete || red_suite {
        return None;
    }
    let output = RunOutput {
        stdout: &result.stdout,
        stderr: &result.stderr,
        exit_code: result.exit_code,
    };
    adapter.parse(&output).executed
}

#[cfg(test)]
#[path = "dry_run_breadth_tests.rs"]
mod tests;
