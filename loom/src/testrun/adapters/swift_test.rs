//! `swift test`: runs SwiftPM tests and reads XCTest and Swift Testing summaries.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::{exact_regex_literal, shell_quote};
use crate::testrun::recognize::{
    combined_output, command_args, has_flag, last_match, pattern, summary_from_counts,
};
use crate::testrun::{RunOutput, RunSummary, TestRunnerAdapter, TestTarget};

mod failed;
#[cfg(test)]
mod summary_tests;
#[cfg(test)]
mod totals_contract_tests;

pub struct SwiftTest;

pub static ADAPTER: SwiftTest = SwiftTest;

const COMMAND: &[&str] = &["swift", "test"];

/// XCTest prints this line for each suite level, ending with the whole run.
static TOTAL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^[ \t]*Executed (\d+) tests?, with (?:\d+ tests? skipped and )?\d+ failures?\b")
});
static FAILED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^[ \t]*Executed \d+ tests?, with (?:\d+ tests? skipped and )?(\d+) failures?\b")
});
/// Swift Testing summary line; the leading symbol differs by platform.
static TESTING_RUN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?m)^(?:[^\sA-Za-z]+[ \t]+)?Test run with (\d+) tests?(?: in \d+ suites?)? (passed|failed) after ",
    )
});
/// A failed test's result line, anchored at both ends: display names and program output can
/// hold the words `failed after`.
static TESTING_FAILED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?m)^(?:[^\sA-Za-z]+[ \t]+)?Test (.+?) failed after \d+(?:\.\d+)? seconds(?: with \d+ issues?(?: \(including \d+ known issues?\))?)?\.\r?$",
    )
});
static TESTING_STARTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^(?:[^\sA-Za-z]+[ \t]+)?Test run started\b"));
static SUITE_STARTED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^(?:Test Suite .* started\b|(?:[^\sA-Za-z]+[ \t]+)?Test run started\b)")
});
static ERROR: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^[^\r\n]*\berror:"));

/// Total and failed test counts across all Swift Testing run lines.
/// Failed is 0 unless a run line reports `failed`; it then counts the failed-test
/// lines (excluding `Test run with ...`), at least 1 and never above the total.
fn testing_counts(text: &str) -> Option<(u64, u64)> {
    let mut total = 0u64;
    let mut seen = false;
    let mut any_failed = false;
    for caps in TESTING_RUN.captures_iter(text) {
        let Ok(count) = caps[1].parse::<u64>() else {
            continue;
        };
        seen = true;
        total = total.saturating_add(count);
        if &caps[2] == "failed" {
            any_failed = true;
        }
    }
    if !seen {
        return None;
    }
    if !any_failed {
        return Some((total, 0));
    }
    let failed_lines = TESTING_FAILED
        .captures_iter(text)
        .filter(|caps| !caps[1].starts_with("run with"))
        .count();
    let failed = u64::try_from(failed_lines).unwrap_or(u64::MAX).max(1);
    Some((total, failed.min(total)))
}

impl TestRunnerAdapter for SwiftTest {
    fn name(&self) -> &'static str {
        "swift-test"
    }

    fn language(&self) -> &'static str {
        "swift"
    }

    /// `swift test` finds its package in the cwd.
    fn run_root_markers(&self) -> &'static [&'static str] {
        &["Package.swift"]
    }

    fn recognizes(&self, argv: &[String]) -> bool {
        command_args(argv, COMMAND).is_some()
    }

    /// `--filter` and `--skip` both limit the test set, with either value form.
    fn is_full_run(&self, argv: &[String]) -> bool {
        let Some(args) = command_args(argv, COMMAND) else {
            return false;
        };
        !has_flag(&args, "--filter") && !has_flag(&args, "--skip")
    }

    fn single_test_command(&self, _file: &str, test: &str, _package_dir: &Path) -> String {
        format!(
            "swift test --filter {}",
            shell_quote(&exact_regex_literal(test))
        )
    }

    fn select_command(&self, _targets: &[TestTarget], _package_dir: &Path) -> Option<String> {
        None
    }

    /// Take the last XCTest suite total and add any Swift Testing run totals;
    /// earlier XCTest lines count nested suites again. A `Test run started`
    /// with no Swift Testing summary and an XCTest total of 0 reports no
    /// counts because the run died before finishing. So does a missing XCTest
    /// total beside a Swift Testing total of 0 when the output shows a crash or
    /// an unfinished XCTest case or suite. An `error:` before the
    /// first suite indicates a build failure only if no counts were parsed.
    /// Concatenating stdout and stderr loses the order of messages across the
    /// two streams.
    fn parse(&self, out: &RunOutput<'_>) -> RunSummary {
        let text = combined_output(out);
        let suite_start = SUITE_STARTED.find(&text).map(|found| found.start());
        let build_failed = ERROR
            .find(&text)
            .is_some_and(|found| suite_start.is_none_or(|start| found.start() < start));
        let xctest = match (last_match(&TOTAL, &text), last_match(&FAILED, &text)) {
            (Some(total), Some(failed)) => Some((total, failed)),
            _ => None,
        };
        let testing = testing_counts(&text);
        let mut summary = match (xctest, testing) {
            (Some((0, _)), None) if TESTING_STARTED.is_match(&text) => RunSummary::default(),
            (None, Some((0, _))) if failed::died(&text) => RunSummary::default(),
            (None, None) => RunSummary::default(),
            _ => {
                let (x_total, x_failed) = xctest.unwrap_or((0, 0));
                let (t_total, t_failed) = testing.unwrap_or((0, 0));
                let total = x_total.saturating_add(t_total);
                let failed = x_failed.saturating_add(t_failed);
                summary_from_counts(Some(total.saturating_sub(failed)), Some(failed), None)
            }
        };
        summary.build_failed = build_failed && summary.executed.is_none();
        summary
    }

    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, self.parse(out).failed)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testrun::command::{assert_one_word, HOSTILE_NAME};
    use crate::testrun::fixture_support::{load, scenarios, words};
    use crate::testrun::{classify, RunOutcome};

    #[test]
    fn swift_filter_uses_xctest_identifier() {
        let command = ADAPTER.single_test_command(
            "Tests/FooTests.swift",
            "ModuleTests.FooTests/testBar",
            Path::new("."),
        );
        assert_eq!(
            command,
            r"swift test --filter '^ModuleTests\.FooTests/testBar$'"
        );
    }

    #[test]
    fn hostile_test_name_stays_one_escaped_pattern() {
        let command = ADAPTER.single_test_command("A.swift", HOSTILE_NAME, Path::new("."));
        assert_one_word(&command, &exact_regex_literal(HOSTILE_NAME));
    }

    #[test]
    fn swift_test_command_recognition() {
        assert!(ADAPTER.recognizes(&words("swift test")));
        assert!(ADAPTER.recognizes(&words("env CI=1 swift test --parallel")));
        assert!(ADAPTER.recognizes(&words("CI=1 swift test")));
        assert!(!ADAPTER.recognizes(&words("swift build")));
    }

    #[test]
    fn swift_test_filter_limits_suite() {
        assert!(ADAPTER.is_full_run(&words("swift test --parallel")));
        assert!(!ADAPTER.is_full_run(&words("swift build")));
        for flag in ["--filter", "--skip"] {
            assert!(!ADAPTER.is_full_run(&words(&format!("swift test {flag} Foo"))));
            assert!(!ADAPTER.is_full_run(&words(&format!("swift test {flag}=Foo"))));
        }
    }

    #[test]
    fn swift_test_has_no_multi_target_command() {
        let targets = [TestTarget {
            file: "Tests/FooTests.swift".to_string(),
            name: Some("ModuleTests.FooTests/testBar".to_string()),
        }];
        assert_eq!(ADAPTER.select_command(&targets, Path::new(".")), None);
    }

    #[test]
    fn parsed_counts_win_over_an_earlier_error_line() {
        let out = RunOutput {
            stdout: concat!(
                "error: a diagnostic printed before the run\n",
                "Test Suite 'All tests' started at 2024-01-01 00:00:00.000\n",
                "Test Case '-[M.T testA]' failed (0.001 seconds).\n",
                "Test Suite 'All tests' failed at 2024-01-01 00:00:00.010.\n",
                "\t Executed 1 test, with 1 failure (0 unexpected) in 0.001 (0.002) seconds\n",
            ),
            stderr: "",
            exit_code: Some(1),
        };
        assert_eq!(classify(&ADAPTER.parse(&out), Some(1)), RunOutcome::Failed);
    }

    #[test]
    fn swift_fixture_outcomes_and_counts() {
        let names = scenarios(ADAPTER.name());
        assert_eq!(names.len(), 5);
        for scenario in names {
            let (stdout, stderr, exit_code) = load(ADAPTER.name(), &scenario);
            let summary = ADAPTER.parse(&RunOutput {
                stdout: &stdout,
                stderr: &stderr,
                exit_code,
            });
            let expected = match scenario.as_str() {
                "one-pass" => RunOutcome::Passed,
                "one-fail" | "suite" => RunOutcome::Failed,
                "no-match" => RunOutcome::NotSelected,
                "build-error" => RunOutcome::BuildFailed,
                other => panic!("unexpected scenario: {other}"),
            };
            assert_eq!(classify(&summary, exit_code), expected, "{scenario}");
            if scenario == "suite" {
                assert_eq!((summary.executed, summary.failed), (Some(3), Some(1)));
            }
        }
    }

    #[test]
    fn swift_testing_passing_counts_with_zero_xctest() {
        let out = RunOutput {
            stdout: concat!(
                "\t Executed 0 tests, with 0 failures (0 unexpected) in 0.000 seconds\n",
                "◇ Test run started.\n",
                "✔ Test run with 2 tests passed after 0.001 seconds.\n",
            ),
            stderr: "",
            exit_code: Some(0),
        };
        let summary = ADAPTER.parse(&out);
        assert_eq!(
            (summary.executed, summary.passed, summary.failed),
            (Some(2), Some(2), Some(0))
        );
        assert_eq!(classify(&summary, Some(0)), RunOutcome::Passed);
    }

    #[test]
    fn swift_testing_fixtures_count_both_libraries() {
        for (scenario, expected_counts) in [
            ("failed/swift-testing-only", (Some(1), Some(1))),
            ("failed/xctest-and-swift-testing", (Some(2), Some(2))),
        ] {
            let (stdout, stderr, exit_code) = load(ADAPTER.name(), scenario);
            let summary = ADAPTER.parse(&RunOutput {
                stdout: &stdout,
                stderr: &stderr,
                exit_code,
            });
            assert_eq!(
                (summary.executed, summary.failed),
                expected_counts,
                "{scenario}"
            );
            assert_eq!(
                classify(&summary, exit_code),
                RunOutcome::Failed,
                "{scenario}"
            );
        }
    }

    #[test]
    fn swift_testing_zero_in_both_is_not_selected() {
        let out = RunOutput {
            stdout: concat!(
                "\t Executed 0 tests, with 0 failures (0 unexpected) in 0.000 seconds\n",
                "◇ Test run started.\n",
                "✔ Test run with 0 tests passed after 0.000 seconds.\n",
            ),
            stderr: "",
            exit_code: Some(0),
        };
        let summary = ADAPTER.parse(&out);
        assert_eq!(
            (summary.executed, summary.passed, summary.failed),
            (Some(0), Some(0), Some(0))
        );
        assert_eq!(classify(&summary, Some(0)), RunOutcome::NotSelected);
    }

    #[test]
    fn swift_testing_started_without_summary_reports_no_counts() {
        let out = RunOutput {
            stdout: concat!(
                "\t Executed 0 tests, with 0 failures (0 unexpected) in 0.000 seconds\n",
                "◇ Test run started.\n",
                "◇ Test crashes() started.\n",
            ),
            stderr: "Fatal error: boom\n",
            exit_code: Some(132),
        };
        let summary = ADAPTER.parse(&out);
        assert_eq!(summary.executed, None);
        assert_eq!(summary.failed, None);
        assert_eq!(classify(&summary, Some(132)), RunOutcome::Unparsed);
    }

    #[test]
    fn swift_testing_counts_edge_cases() {
        assert_eq!(testing_counts("no summary here"), None);
        assert_eq!(
            testing_counts("Test run with 2 tests failed after 0.001 seconds with 5 issues.\n"),
            Some((2, 1))
        );
        assert_eq!(
            testing_counts(concat!(
                "✘ Test a() failed after 0.001 seconds.\n",
                "✘ Test b() failed after 0.001 seconds.\n",
                "✘ Test c() failed after 0.001 seconds.\n",
                "✘ Test run with 2 tests in 1 suite failed after 0.002 seconds.\n",
            )),
            Some((2, 2))
        );
        assert_eq!(
            testing_counts(concat!(
                "Test run with 2 tests passed after 0.001 seconds.\n",
                "✘ Test x() failed after 0.001 seconds.\n",
                "Test run with 3 tests failed after 0.002 seconds.\n",
            )),
            Some((5, 1))
        );
        assert_eq!(
            testing_counts(concat!(
                "✘ Test a() failed after 0.001 seconds with 2 issues (including 1 known issue).\n",
                "✘ Test b() failed after 0.001 seconds with 2 issues (including 1 known issue).\n",
                "✘ Test run with 3 tests failed after 0.002 seconds with 4 issues.\n",
            )),
            Some((3, 2))
        );
    }
}
