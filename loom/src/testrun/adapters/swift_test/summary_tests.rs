//! Summaries read from output that mixes crashes, skips and look-alike lines.

use super::ADAPTER;
use crate::testrun::{classify, RunOutcome, RunOutput, RunSummary, TestRunnerAdapter};

fn parse(stdout: &str, stderr: &str, exit_code: i32) -> RunSummary {
    ADAPTER.parse(&RunOutput {
        stdout,
        stderr,
        exit_code: Some(exit_code),
    })
}

fn counts(summary: &RunSummary) -> (Option<u64>, Option<u64>, Option<u64>) {
    (summary.executed, summary.passed, summary.failed)
}

const EMPTY_TESTING_RUN: &str = "\
◇ Test run started.
✔ Test run with 0 tests passed after 0.001 seconds.
";

#[test]
fn a_crash_before_any_xctest_total_reports_no_counts() {
    let started = "Test Suite 'All tests' started at 2026-01-01 00:00:00.000\n";
    let case = "Test Case 'M.C.testX' started.\n";
    let crash = "Fatal error: stub\nerror: Exited with unexpected signal code 4\n";
    for (stdout, stderr) in [
        (format!("{started}{case}{EMPTY_TESTING_RUN}"), crash),
        (format!("{started}{case}{EMPTY_TESTING_RUN}"), ""),
        (format!("{started}{EMPTY_TESTING_RUN}"), ""),
        (EMPTY_TESTING_RUN.to_owned(), crash),
    ] {
        let summary = parse(&stdout, stderr, 1);
        assert_eq!(summary.executed, None, "{stdout}{stderr}");
        assert!(!summary.build_failed, "{stdout}{stderr}");
        assert_eq!(classify(&summary, Some(1)), RunOutcome::Unparsed);
    }
}

#[test]
fn zero_in_both_libraries_without_a_crash_reads_as_zero() {
    let summary = parse(EMPTY_TESTING_RUN, "", 0);
    assert_eq!(counts(&summary), (Some(0), Some(0), Some(0)));
}

#[test]
fn a_run_start_quoted_inside_a_line_does_not_mark_a_dead_run() {
    let stdout = "log: Test run started\n\t Executed 0 tests, with 0 failures (0 unexpected) in 0.000 seconds\n";
    assert_eq!(parse(stdout, "", 0).executed, Some(0));
}

#[test]
fn look_alike_lines_of_a_passing_run_are_not_failures() {
    for line in [
        "✔ Test \"login failed after timeout\" passed after 0.001 seconds.",
        "Test connection failed after 3 attempts",
        "Test upload failed after 2 seconds.",
    ] {
        let stdout = format!("{line}\n✔ Test run with 1 test passed after 0.001 seconds.\n");
        let summary = parse(&stdout, "", 0);
        assert_eq!(counts(&summary), (Some(1), Some(1), Some(0)), "{line}");
    }
}

#[test]
fn only_result_lines_count_in_a_failed_run() {
    let stdout = "\
Test connection failed after 3 attempts
✔ Test \"login failed after timeout\" passed after 0.001 seconds.
✘ Test a() failed after 0.001 seconds with 2 issues.
✘ Test run with 3 tests failed after 0.002 seconds with 2 issues.
";
    let summary = parse(stdout, "", 1);
    assert_eq!(counts(&summary), (Some(3), Some(2), Some(1)));
}

#[test]
fn xctest_totals_with_skipped_tests_are_read() {
    for (totals, expected) in [
        ("1 test skipped and 0 failures", (Some(3), Some(3), Some(0))),
        ("2 tests skipped and 1 failure", (Some(3), Some(2), Some(1))),
    ] {
        let stdout = format!(
            "\t Executed 3 tests, with {totals} (0 unexpected) in 0.001 (0.002) seconds\n{EMPTY_TESTING_RUN}"
        );
        let exit = i32::from(expected.2 != Some(0));
        let summary = parse(&stdout, "", exit);
        assert_eq!(counts(&summary), expected, "{totals}");
        let outcome = if exit == 0 {
            RunOutcome::Passed
        } else {
            RunOutcome::Failed
        };
        assert_eq!(classify(&summary, Some(exit)), outcome, "{totals}");
    }
}
