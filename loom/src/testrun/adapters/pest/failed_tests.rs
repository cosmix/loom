use regex::Regex;

use super::super::{ADAPTER, FILTER_FLAGS};
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, RunSummary, TestRunnerAdapter};

fn parse_fixture(adapter_name: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter_name, scenario);
    let out = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    ADAPTER.failed_tests(&out)
}

fn narrow(command: &str, failed: &[&str]) -> Option<Vec<String>> {
    let failed: Vec<String> = failed.iter().map(|name| (*name).to_string()).collect();
    ADAPTER.failed_only_argv(&words(command), &failed)
}

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    assert_eq!(
        parse_fixture("pest", "failed/one-fail.multi"),
        Some(owned(&[
            r"Tests\Feature\ExampleTest > beta fails",
            r"Tests\Feature\ExampleTest > it can add numbers",
        ]))
    );
    assert_eq!(
        parse_fixture("pest", "failed/one-fail.data-set"),
        Some(owned(&[
            r#"Tests\Unit\ExampleTest > it adds with data set "(1, 2)""#,
        ]))
    );
    for scenario in ["one-fail", "suite"] {
        assert_eq!(
            parse_fixture("pest", scenario),
            Some(owned(&[r"Tests\Feature\ExampleTest > beta fails"])),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in ["one-pass", "no-match"] {
        assert_eq!(parse_fixture("pest", scenario), None, "{scenario}");
    }
    let (stdout, stderr, exit_code) = load("pest", "one-fail");
    let out = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    let build_failed = RunSummary {
        failed: Some(1),
        build_failed: true,
        ..RunSummary::default()
    };
    assert_eq!(super::failed_tests(&out, &build_failed), None);
}

#[test]
fn a_foreign_failure_line_names_none() {
    assert_eq!(parse_fixture("cargo-test", "one-fail"), None);
    assert_eq!(parse_fixture("phpunit", "one-fail"), None);
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("pest", "failed/one-fail.multi");
    let raised_count = stdout.replacen("2 failed", "3 failed", 1);
    assert_ne!(raised_count, stdout);
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &raised_count,
            stderr: &stderr,
            exit_code,
        }),
        None
    );

    let deleted_heading = stdout.replacen(
        r"   FAILED  Tests\Feature\ExampleTest > it can add numbers",
        "",
        1,
    );
    assert_ne!(deleted_heading, stdout);
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &deleted_heading,
            stderr: &stderr,
            exit_code,
        }),
        None
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        narrow(
            "vendor/bin/pest tests/Feature",
            &[r"Tests\Feature\ExampleTest > beta fails"],
        ),
        Some(owned(&[
            "vendor/bin/pest",
            "--filter",
            r"~\A(?:Tests\\Feature\\ExampleTest::beta fails)\z~",
            "tests/Feature",
        ]))
    );
    assert_eq!(
        narrow(
            "php vendor/bin/pest --compact",
            &[r"A\B > it can add numbers"],
        ),
        Some(owned(&[
            "php",
            "vendor/bin/pest",
            "--filter",
            r"~\A(?:A\\B::it can add numbers)\z~",
            "--compact",
        ]))
    );
    for flag in FILTER_FLAGS {
        assert_eq!(
            narrow(&format!("vendor/bin/pest {flag} x"), &[r"A\B > beta fails"]),
            None,
            "{flag}"
        );
    }
    assert_eq!(narrow("vendor/bin/pest", &[]), None);
    assert_eq!(narrow("vendor/bin/phpunit", &[r"A\B > beta fails"]), None);
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    assert_eq!(
        narrow(
            "vendor/bin/pest",
            &[r#"Tests\Unit\ExampleTest > it adds with data set "(1, 2)""#],
        ),
        None
    );
    assert_eq!(
        narrow("vendor/bin/pest", &[r"Tests\Unit\ExampleTest > a (b)+"]),
        None
    );
    assert_eq!(narrow("vendor/bin/pest", &[r"A\B+C > beta fails"]), None);

    let argv = narrow("vendor/bin/pest", &[r"A\B > beta fails"]).expect("valid pest name");
    let pattern = &argv[2];
    assert_eq!(pattern, r"~\A(?:A\\B::beta fails)\z~");
    let inner = pattern
        .strip_prefix('~')
        .and_then(|rest| rest.strip_suffix('~'))
        .expect("tilde-delimited pattern");
    let regex = Regex::new(inner).expect("valid regex");
    assert!(regex.is_match(r"A\B::beta fails"));
    assert!(!regex.is_match(r"A\B::beta fails extra"));
    assert!(!regex.is_match(r"OtherA\B::beta fails"));
    assert!(!regex.is_match("AB::beta fails"));
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let failed = [r"Tests\Feature\ExampleTest > beta fails"];
    assert!(narrow("vendor/bin/pest tests/Feature", &failed).is_some());
    for flag in ["--bail", "--retry", "--stop-on-failure", "--stop-on-defect"] {
        assert_eq!(
            narrow(&format!("vendor/bin/pest {flag} tests/Feature"), &failed),
            None,
            "{flag}"
        );
    }
}

#[test]
fn skipped_or_flagged_tests_leave_failures_unaccounted() {
    let (stdout, stderr, exit_code) = load("pest", "failed/one-fail.multi");
    let argv = words("vendor/bin/pest");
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
        "1 skipped",
        "1 incomplete",
        "1 risky",
        "1 warning",
        "2 warnings",
        "1 notice",
        "1 deprecated",
    ] {
        let flagged = stdout.replacen("2 failed,", &format!("2 failed, {extra},"), 1);
        assert_ne!(flagged, stdout);
        assert!(!accounts(&flagged), "{extra}");
    }
}

/// A heading may carry the exception class, right-aligned after spaces.
#[test]
fn an_exception_class_after_a_heading_is_not_part_of_the_name() {
    let stdout =
        "   FAILED  Tests\\Unit\\ExampleTest > beta fails      ExpectationFailedException\n  \
                  Failed asserting.\n\n  Tests:    1 failed, 1 passed (2 assertions)\n";
    let out = RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(1),
    };
    assert_eq!(
        ADAPTER.failed_tests(&out),
        Some(owned(&[r"Tests\Unit\ExampleTest > beta fails"]))
    );
    let spaced = stdout.replace("beta fails      Expect", "beta  fails      Expect");
    let out = RunOutput {
        stdout: &spaced,
        stderr: "",
        exit_code: Some(1),
    };
    assert_eq!(ADAPTER.failed_tests(&out), None);
}
