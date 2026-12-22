use regex::Regex;

use super::super::ADAPTER;
use super::failed_tests;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, RunSummary, TestRunnerAdapter};

fn parse_fixture(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    let output = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    ADAPTER.failed_tests(&output)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    assert_eq!(
        parse_fixture("phpunit", "failed/one-fail.multi"),
        Some(strings(&[
            "ExampleTest::testBoom",
            "ExampleTest::testBetaFails",
        ]))
    );
    assert_eq!(
        parse_fixture("phpunit", "failed/one-fail.data-set"),
        Some(strings(&[
            r"Tests\Unit\ExampleTest::testAdds with data set #1 (1, 2)",
            r#"Tests\Unit\ExampleTest::testAdds with data set "two" (2, 3)"#,
        ]))
    );
    assert_eq!(
        parse_fixture("phpunit", "one-fail"),
        Some(strings(&["ExampleTest::testBetaFails"]))
    );
    assert_eq!(
        parse_fixture("phpunit", "suite"),
        Some(strings(&["ExampleTest::testBetaFails"]))
    );
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    assert_eq!(parse_fixture("phpunit", "one-pass"), None);
    assert_eq!(parse_fixture("phpunit", "no-match"), None);

    let (stdout, stderr, exit_code) = load("phpunit", "one-fail");
    let output = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    let build_failed = RunSummary {
        failed: Some(1),
        build_failed: true,
        ..RunSummary::default()
    };
    assert_eq!(failed_tests(&output, &build_failed), None);
}

#[test]
fn a_foreign_failure_line_names_none() {
    assert_eq!(parse_fixture("cargo-test", "one-fail"), None);
    assert_eq!(parse_fixture("pest", "one-fail"), None);
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("phpunit", "failed/one-fail.multi");

    let raised = stdout.replacen("Errors: 1, Failures: 1", "Errors: 1, Failures: 2", 1);
    assert_ne!(raised, stdout);
    let raised_out = RunOutput {
        stdout: &raised,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&raised_out), None);

    let cut_start = stdout.find("There was 1 error:").expect("error section");
    let cut_end = stdout
        .find("There was 1 failure:")
        .expect("failure section");
    let without_errors = format!("{}{}", &stdout[..cut_start], &stdout[cut_end..]);
    let missing_out = RunOutput {
        stdout: &without_errors,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&missing_out), None);
}

#[test]
fn risky_and_warning_sections_are_not_failures() {
    let (stdout, stderr, exit_code) = load("phpunit", "failed/one-fail.multi");
    let extra = "\n--\n\nThere was 1 risky test:\n\n1) ExampleTest::testRisky\nThis test did not perform any assertions\n\n--\n\nThere was 1 warning:\n\n1) ExampleTest::testWarn\n\nFAILURES!";
    let modified = stdout.replacen("\nFAILURES!", extra, 1);
    assert_ne!(modified, stdout);
    let output = RunOutput {
        stdout: &modified,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(
        ADAPTER.failed_tests(&output),
        Some(strings(&[
            "ExampleTest::testBoom",
            "ExampleTest::testBetaFails",
        ]))
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("vendor/bin/phpunit --colors=always tests/Unit"),
            &strings(&[r"Tests\Unit\ExampleTest::testA"]),
        ),
        Some(strings(&[
            "vendor/bin/phpunit",
            "--filter",
            r"~\A(?:Tests\\Unit\\ExampleTest::testA)\z~",
            "--colors=always",
            "tests/Unit",
        ]))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("php vendor/bin/phpunit"),
            &strings(&["ExampleTest::testBoom", "ExampleTest::testBetaFails"]),
        ),
        Some(strings(&[
            "php",
            "vendor/bin/phpunit",
            "--filter",
            r"~\A(?:ExampleTest::testBoom|ExampleTest::testBetaFails)\z~",
        ]))
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let name = "ExampleTest::test.a|b+c(1)~";
    let narrowed = ADAPTER
        .failed_only_argv(&words("vendor/bin/phpunit"), &strings(&[name]))
        .expect("narrowed argv");
    let expected_filter = r"~\A(?:ExampleTest::test\.a\|b\+c\(1\)\~)\z~";
    assert_eq!(
        narrowed,
        strings(&["vendor/bin/phpunit", "--filter", expected_filter])
    );

    let regex = Regex::new(&expected_filter[1..expected_filter.len() - 1]).expect("valid regex");
    assert!(regex.is_match(name));
    assert!(!regex.is_match("ExampleTest::testXa|b+c(1)~"));
    assert!(!regex.is_match("ExampleTest::test.a"));
    assert!(!regex.is_match("ExampleTest::test.a|b+c(1)~extra"));

    let any = strings(&["ExampleTest::testA"]);
    assert_eq!(
        ADAPTER.failed_only_argv(&words("vendor/bin/phpunit --filter x"), &any),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("vendor/bin/phpunit --group slow"), &any),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("vendor/bin/phpunit"),
            &strings(&["T::testAdds with data set #1 (1, 2)"]),
        ),
        None
    );
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let flags = [
        "--stop-on-defect",
        "--stop-on-error",
        "--stop-on-failure",
        "--stop-on-warning",
        "--stop-on-risky",
        "--stop-on-deprecation",
        "--stop-on-notice",
        "--stop-on-skipped",
        "--stop-on-incomplete",
    ];
    let failed = strings(&["ExampleTest::testA"]);
    assert!(ADAPTER
        .failed_only_argv(&words("vendor/bin/phpunit tests/Unit"), &failed)
        .is_some());
    for flag in flags {
        let argv = words(&format!("vendor/bin/phpunit {flag} tests/Unit"));
        assert_eq!(ADAPTER.failed_only_argv(&argv, &failed), None, "{flag}");
    }
}

#[test]
fn skipped_or_flagged_tests_leave_failures_unaccounted() {
    let (stdout, stderr, exit_code) = load("phpunit", "failed/one-fail.multi");
    let argv = words("vendor/bin/phpunit");
    let summary = "Errors: 1, Failures: 1.";
    let accounts = |stdout: &str| {
        let out = RunOutput {
            stdout,
            stderr: &stderr,
            exit_code,
        };
        let names = ADAPTER.failed_tests(&out).expect("both failures are named");
        ADAPTER.names_every_failure(&argv, &out, &names)
    };
    assert!(accounts(&stdout));
    for extra in [
        "Skipped: 1",
        "Incomplete: 1",
        "Risky: 1",
        "Warnings: 1",
        "Notices: 2",
        "Deprecations: 1",
        "PHPUnit Deprecations: 3",
    ] {
        let flagged = stdout.replace(summary, &format!("Errors: 1, Failures: 1, {extra}."));
        assert_ne!(flagged, stdout);
        assert!(!accounts(&flagged), "{extra}");
    }
}

#[test]
fn an_item_line_out_of_sequence_names_none() {
    let (stdout, stderr, exit_code) = load("phpunit", "failed/one-fail.multi");
    let item = "1) ExampleTest::testBetaFails\n";
    for stray in ["1) ExampleTest::testOther\n", "7) Tests\\A::testOther\n"] {
        let ambiguous = stdout.replacen(item, &format!("{item}{stray}"), 1);
        assert_ne!(ambiguous, stdout);
        let out = RunOutput {
            stdout: &ambiguous,
            stderr: &stderr,
            exit_code,
        };
        assert_eq!(ADAPTER.failed_tests(&out), None, "{stray}");
    }
    let prose = stdout.replacen(item, &format!("{item}7) a numbered message line\n"), 1);
    let out = RunOutput {
        stdout: &prose,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&out).map(|names| names.len()), Some(2));
}
