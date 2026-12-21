//! Whether the failed tests a run's output names account for every failure of
//! that run. Only then may a later run execute those names alone: a failure
//! without a name, or a test the run never reached, would pass unexecuted.
//! Each function therefore wants evidence that the run reached its end and
//! every other test passed; output it cannot read is no evidence.
//! Each function is one runner's answer to
//! [`super::TestRunnerAdapter::names_every_failure`].

use std::sync::LazyLock;

use regex::Regex;

use super::command::distinct;
use super::recognize::{
    combined_output, command_args, count_matches, last_match, pattern, split_double_dash,
    sum_matches,
};
use super::unfinished::{names as captured, GO_END, GO_RUN};
use super::{RunOutput, RunSummary};

/// The start of the banner pytest prints when its session ends early
/// (`stopping after 1 failures`, `Interrupted`, `KeyboardInterrupt`). A narrow
/// terminal leaves one `!` on each side; a reason can span lines.
static PYTEST_ABORTED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^!+ "));
/// Plugins skip or xfail a test because another one failed, and the summary
/// does not say why a test was.
static PYTEST_NOT_RUN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[^\n]*\b\d+ (?:skipped|xfailed)\b[^\n]*\bin \d+(?:\.\d+)?s\b"));
static PYTEST_ERRORS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[^\n]*\b(\d+) errors?\b[^\n]*\bin \d+(?:\.\d+)?s\b"));
static NEXTEST_TIMED_OUT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*Summary \[[^\]\r\n]+\]\s+[^\r\n]*?\b(\d+) timed out\b"));
static NEXTEST_EXEC_FAILED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*Summary \[[^\]\r\n]+\]\s+[^\r\n]*?\b(\d+) exec failed\b"));
/// `Test Suites: 1 failed, 1 of 3 total` when jest stopped before the end.
static JEST_SUITES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^Test Suites:[ \t]*([^\r\n]*)"));
static JEST_RAN: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(\d+) (?:failed|passed)\b"));
static JEST_TOTAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(\d+) total\b"));
static VITEST_FILES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[ \t]*Test Files[ \t]+([^\r\n]+)$"));
static VITEST_TESTS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[ \t]*Tests[ \t]+([^\r\n]+)$"));
/// Without `skipped`: a run that `bail` cancels marks tests skipped too.
static VITEST_RAN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\b(\d+) (?:failed|passed|expected fail|todo)\b"));
static VITEST_TOTAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\((\d+)\)[ \t]*$"));
static LIBTEST_RUNNING: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^running \d+ tests?\b"));
static LIBTEST_RESULT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^test result: "));
static LIBTEST_RESULT_FAILED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^test result: FAILED"));
static CARGO_TARGET_FAILED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^error: (?:doc)?test failed, to rerun pass `[^`\n]*`"));

/// The default rule: the runner counted its failures, there are as many as
/// there are names, and no test is shown still running.
pub(super) fn counted(failed: Option<u64>, names: usize) -> bool {
    failed == u64::try_from(names).ok()
}

/// Whether the output shows no test started and left unfinished.
pub(super) fn none_unfinished(unfinished: Option<Vec<String>>) -> bool {
    unfinished.is_none_or(|tests| tests.is_empty())
}

/// Whether every test of `summary` that ran passed or is one of `failures`.
fn all_ran(summary: &RunSummary, failures: Option<u64>) -> bool {
    let total = summary
        .passed
        .unwrap_or(0)
        .saturating_add(failures.unwrap_or(0));
    summary.executed == Some(total)
}

/// pytest names a test whose setup or teardown errored beside the failed
/// ones, and counts the two apart. Its exit code is 1 only when the session
/// ran and tests failed.
pub(super) fn pytest(summary: &RunSummary, out: &RunOutput<'_>, names: usize) -> bool {
    let text = combined_output(out);
    let errors = last_match(&PYTEST_ERRORS, &text);
    let stopped = PYTEST_ABORTED.is_match(&text) || PYTEST_NOT_RUN.is_match(&text);
    if stopped || out.exit_code != Some(1) || (summary.failed.is_none() && errors.is_none()) {
        return false;
    }
    let failures = summary
        .failed
        .unwrap_or(0)
        .saturating_add(errors.unwrap_or(0));
    counted(Some(failures), names)
}

/// `go test` counts top-level tests only, while the names include subtests.
pub(super) fn go_test(summary: &RunSummary, out: &RunOutput<'_>, names: &[String]) -> bool {
    counted(summary.failed, go_top_level(names)) && go_packages_finished(&combined_output(out))
}

/// How many top-level tests `names` belong to.
pub(super) fn go_top_level(names: &[String]) -> usize {
    distinct(names.iter().filter_map(|name| name.split('/').next())).len()
}

/// Whether every package ran all its tests and only named tests failed. The
/// lines up to a package's `ok` or `FAIL` line are its output.
fn go_packages_finished(text: &str) -> bool {
    let mut lines = Vec::new();
    for line in text.lines() {
        let passed = line.starts_with("ok ") || line.starts_with("ok\t");
        if !passed && !line.starts_with("FAIL\t") {
            lines.push(line);
        } else if go_package_finished(&lines, passed) {
            lines.clear();
        } else {
            return false;
        }
    }
    // What follows the last package holds no test of its own.
    !lines.iter().any(|line| mentions_go_test(line))
}

/// Whether the package that printed `lines` ended every test it started. One
/// that failed also shows a failed test and, as its last line, the `FAIL` that
/// `testing` prints after the last test: a panic, a fatal log or an exit
/// prints none. Without `-v` no test start is printed, and the `FAIL` line is
/// the evidence.
fn go_package_finished(lines: &[&str], passed: bool) -> bool {
    let (mut started, mut ended, mut failed) = (Vec::new(), Vec::new(), false);
    for line in lines.iter().filter(|line| mentions_go_test(line)) {
        if let Some(name) = first_name(&GO_RUN, line) {
            started.push(name);
        } else if let Some(name) = first_name(&GO_END, line) {
            ended.push(name);
            failed |= line.starts_with("--- FAIL: ");
        } else {
            // Output without a newline came before it, and hides the result.
            return false;
        }
    }
    started.sort_unstable();
    ended.sort_unstable();
    let last = lines.iter().rfind(|line| !line.starts_with("coverage: "));
    (started.is_empty() || started == ended)
        && failed != passed
        && (passed || last == Some(&"FAIL"))
}

/// Whether `line` holds a test's start or result, wherever in the line.
fn mentions_go_test(line: &str) -> bool {
    ["=== RUN ", "--- PASS: ", "--- FAIL: ", "--- SKIP: "]
        .iter()
        .any(|marker| line.contains(marker))
}

fn first_name<'t>(re: &'t Regex, line: &'t str) -> Option<&'t str> {
    captured(re, line).next()
}

/// nextest counts timed out and unstartable tests apart from failed ones. A
/// cancelled run's summary reads `2/5 tests run`, which gives no count.
pub(super) fn nextest(summary: &RunSummary, out: &RunOutput<'_>, names: usize) -> bool {
    let text = combined_output(out);
    let others = [&NEXTEST_TIMED_OUT, &NEXTEST_EXEC_FAILED]
        .iter()
        .filter_map(|re| last_match(re, &text))
        .fold(0, u64::saturating_add);
    let failures = summary.failed.map(|failed| failed.saturating_add(others));
    counted(failures, names) && all_ran(summary, failures)
}

/// jest runs whole files, so its `Test Suites:` line shows whether it reached
/// the end. A file that did not load or a crashed worker has no test name.
pub(super) fn jest(summary: &RunSummary, out: &RunOutput<'_>, names: usize) -> bool {
    let text = combined_output(out);
    counted(summary.failed, names)
        && !text.contains("Test suite failed to run")
        && adds_up(&text, &JEST_SUITES, &JEST_RAN, &JEST_TOTAL)
}

/// vitest stops inside a file too, so both its file and its test counts must
/// add up. A failed hook, a crashed worker and a type error have no test name.
pub(super) fn vitest(summary: &RunSummary, out: &RunOutput<'_>, names: usize) -> bool {
    let text = combined_output(out);
    counted(summary.failed, names)
        && !text.contains("Failed Suites")
        && !text.contains("Unhandled ")
        && [&VITEST_FILES, &VITEST_TESTS]
            .iter()
            .all(|line| adds_up(&text, line, &VITEST_RAN, &VITEST_TOTAL))
}

/// Whether the counts `states` reads on the last summary `line` of `text` sum
/// to its `total`.
fn adds_up(text: &str, line: &Regex, states: &Regex, total: &Regex) -> bool {
    let Some(line) = captured(line, text).last() else {
        return false;
    };
    let total = last_match(total, line);
    total.is_some() && sum_matches(states, line) == total
}

/// Plain `cargo test` stops at the first target that fails and runs doctests
/// last, so names are complete only under `--no-fail-fast` or when the command
/// selects one target of one package. Every test binary must also have
/// reported its result, for every test it started: one that crashed names none
/// of its failures.
pub(super) fn cargo_test(
    summary: &RunSummary,
    argv: &[String],
    out: &RunOutput<'_>,
    names: usize,
) -> bool {
    let Some(args) = command_args(argv, &["cargo", "test"]) else {
        return false;
    };
    let (args, _) = split_double_dash(&args);
    let text = combined_output(out);
    let complete = args.iter().any(|word| word == "--no-fail-fast") || runs_one_target(args, &text);
    complete
        && every_binary_reported(&text)
        && counted(summary.failed, names)
        && all_ran(summary, summary.failed)
}

fn every_binary_reported(text: &str) -> bool {
    count_matches(&LIBTEST_RUNNING, text) == count_matches(&LIBTEST_RESULT, text)
        && count_matches(&CARGO_TARGET_FAILED, text) <= count_matches(&LIBTEST_RESULT_FAILED, text)
}

/// One of `--lib`, `--doc`, `--test X`, `--bin X`, `--example X` or `--bench
/// X`, in one package. Without `-p`, a workspace runs the target in every
/// member, which cargo shows by naming a package in its rerun hint.
fn runs_one_target(args: &[String], text: &str) -> bool {
    let (mut targets, mut packages) = (0, 0);
    for word in args {
        let flag = word.split('=').next().unwrap_or(word);
        match flag {
            "--lib" | "--doc" | "--test" | "--bin" | "--example" | "--bench" => targets += 1,
            "--bins" | "--tests" | "--examples" | "--benches" | "--all-targets" => return false,
            "--workspace" | "--all" => return false,
            "--package" => packages += 1,
            _ if word.starts_with("-p") => packages += 1,
            _ => {}
        }
    }
    let names_a_package = CARGO_TARGET_FAILED
        .find_iter(text)
        .any(|hint| hint.as_str().contains("-p "));
    targets == 1 && (packages == 1 || (packages == 0 && !names_a_package))
}
