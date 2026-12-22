use super::*;
use crate::testrun::fixture_support::{load, words};

const TWO_FAILS: &str = "test_multi.MultiTests.test_two_fails";
const FIVE_RAISES: &str = "test_multi.MultiTests.test_five_raises";

fn fixture_names(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn stderr_names(stderr: &str) -> Option<Vec<String>> {
    ADAPTER.failed_tests(&RunOutput {
        stdout: "",
        stderr,
        exit_code: Some(1),
    })
}

fn without_unexpected_success(scenario: &str) -> String {
    let (_, stderr, _) = load("unittest", scenario);
    stderr.replace(", unexpected successes=1", "")
}

fn assert_names(actual: Option<Vec<String>>, expected: &[&str], scenario: &str) {
    assert_eq!(
        actual,
        Some(expected.iter().map(|name| name.to_string()).collect()),
        "{scenario}"
    );
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let cases: &[(&str, &[&str])] = &[
        ("one-fail", &["test_fixture.FixtureTests.test_beta_fails"]),
        ("suite", &["test_fixture.FixtureTests.test_beta_fails"]),
        ("failed/error", &["test_error.ErrorTests.test_boom_raises"]),
        ("failed/selected-multi", &[FIVE_RAISES, TWO_FAILS]),
        (
            "failed/selected-nested",
            &["test_nested.Outer.InnerTests.test_deep_fails"],
        ),
    ];
    for (scenario, expected) in cases {
        assert_names(fixture_names("unittest", scenario), expected, scenario);
    }
    for scenario in ["failed/multi", "failed/multi-quiet"] {
        let stderr = without_unexpected_success(scenario);
        assert_names(
            stderr_names(&stderr),
            &[
                FIVE_RAISES,
                "test_multi.MultiTests.test_four_fails",
                TWO_FAILS,
            ],
            scenario,
        );
    }
}

#[test]
fn a_class_fixture_loader_or_pattern_failure_names_nothing() {
    for scenario in [
        "failed/nested",
        "failed/pattern",
        "failed/load-error",
        "failed/selected-pattern",
        "no-match",
    ] {
        assert_eq!(fixture_names("unittest", scenario), None, "{scenario}");
    }
}

#[test]
fn a_passing_run_names_nothing() {
    for scenario in ["one-pass", "killed/plain", "killed/verbose"] {
        assert_eq!(fixture_names("unittest", scenario), None, "{scenario}");
    }
}

#[test]
fn an_unexpected_success_names_nothing() {
    for scenario in ["failed/multi", "failed/multi-quiet"] {
        assert_eq!(fixture_names("unittest", scenario), None, "{scenario}");
    }
}

#[test]
fn a_count_mismatch_gives_none() {
    let stderr = without_unexpected_success("failed/multi");
    assert_eq!(stderr_names(&stderr).map(|names| names.len()), Some(3));
    let mismatch = stderr.replace("failures=2, errors=1", "failures=1, errors=1");
    assert_eq!(stderr_names(&mismatch), None);
}

#[test]
fn the_older_header_form_gives_the_class_dotted_with_the_method() {
    let stderr = "FAIL: test_x (mod.Cls)\n\nRan 1 test in 0.1s\n\nFAILED (failures=1)\n";
    assert_names(stderr_names(stderr), &["mod.Cls.test_x"], "older header");
}

#[test]
fn repeated_subtest_headers_cannot_account_for_two_failures() {
    let stderr = "FAIL: test_x (mod.Cls.test_x) (i=1)\n\
                  FAIL: test_x (mod.Cls.test_x) (i=2)\n\
                  Ran 1 test in 0.1s\n\nFAILED (failures=2)\n";
    assert_eq!(stderr_names(stderr), None);
    let one = stderr.replace("FAIL: test_x (mod.Cls.test_x) (i=2)\n", "");
    let one = one.replace("failures=2", "failures=1");
    assert_names(stderr_names(&one), &["mod.Cls.test_x"], "one subtest");
}

#[test]
fn narrowing_replaces_the_operands_and_keeps_the_options() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("python3 -m unittest test_multi -v"),
            &[TWO_FAILS.to_string(), FIVE_RAISES.to_string()],
        ),
        Some(words(&format!(
            "python3 -m unittest -v {TWO_FAILS} {FIVE_RAISES}"
        )))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("uv run python -m unittest tests/test_x.py -k fast -q"),
            &words("test_x.ATests.test_fast"),
        ),
        Some(words(
            "uv run python -m unittest -k fast -q test_x.ATests.test_fast"
        ))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("env PYTHONPATH=tests ./bin/python3 -m unittest --durations 3 test_multi -b"),
            &words(TWO_FAILS),
        ),
        Some(words(&format!(
            "env PYTHONPATH=tests ./bin/python3 -m unittest --durations 3 -b {TWO_FAILS}"
        )))
    );
}

#[test]
fn discover_and_start_directory_give_none() {
    for args in [
        "discover",
        "discover -s tests",
        "-s x a",
        "--start-directory=x a",
        "-p test_*.py a",
        "--pattern=test_*.py a",
        "-t x a",
        "--top-level-directory=x a",
        "-- a",
    ] {
        let argv = words(&format!("python3 -m unittest {args}"));
        assert_eq!(
            ADAPTER.failed_only_argv(&argv, &words(TWO_FAILS)),
            None,
            "{args}"
        );
    }
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let command = "python3 -m unittest test_multi";
    let failed = words(TWO_FAILS);
    for flag in ["-f", "-vf", "--failfast", "--fail", "--f", "-kfoo"] {
        let argv = words(&format!("{command} {flag}"));
        assert_eq!(ADAPTER.failed_only_argv(&argv, &failed), None, "{flag}");
    }
    assert!(ADAPTER.failed_only_argv(&words(command), &failed).is_some());
    assert!(ADAPTER
        .failed_only_argv(&words(&format!("{command} -v -b")), &failed)
        .is_some());
}

#[test]
fn a_name_with_pattern_characters_gives_none() {
    let argv = words("python3 -m unittest test_multi");
    for id in [
        "mod.Cls.test x",
        "mod.Cls.test_(x)",
        "mod.Cls.test..x",
        "mod.Cls.test\nx",
        "mod.Cls.test\0x",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&argv, &[id.to_string()]),
            None,
            "{id:?}"
        );
    }
    // The header preserves the method boundary even when the method contains a dot.
    let stderr = "FAIL: test_x.y (mod.Cls.test_x.y)\nRan 1 test in 0.1s\nFAILED (failures=1)\n";
    assert_eq!(stderr_names(stderr), None);
}

#[test]
fn narrowing_requires_a_unittest_command_and_failed_names() {
    assert_eq!(
        ADAPTER.failed_only_argv(&words("python3 -m pytest"), &words(TWO_FAILS)),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("python3 -m unittest"), &[]),
        None
    );
}

#[test]
fn unittest_ignores_other_runners_failures() {
    for adapter in [
        "cargo-test",
        "cargo-nextest",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "bun-test",
        "mocha",
        "node-test",
        "minitest",
        "rspec",
    ] {
        for scenario in ["one-fail", "suite"] {
            assert_eq!(
                fixture_names(adapter, scenario),
                None,
                "{adapter}/{scenario}"
            );
        }
    }
}
