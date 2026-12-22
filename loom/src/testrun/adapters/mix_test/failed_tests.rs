use super::super::ADAPTER;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, TestRunnerAdapter};

fn fixture_failed(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    let out = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    ADAPTER.failed_tests(&out)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn a_failing_fixture_names_its_failed_tests() {
    assert_eq!(
        fixture_failed("mix-test", "one-fail"),
        Some(strings(&["test/alpha_test.exs:10"]))
    );
    assert_eq!(
        fixture_failed("mix-test", "suite"),
        Some(strings(&["test/alpha_test.exs:10"]))
    );
    assert_eq!(
        fixture_failed("mix-test", "failed/two-failures"),
        Some(strings(&[
            "test/alpha_test.exs:10",
            "test/parser_test.exs:22",
            "test/lexer_test.exs:14",
            "test/quote_test.exs:5",
        ]))
    );
    assert_eq!(
        fixture_failed("mix-test", "failed/two-failures-trace"),
        Some(strings(&[
            "test/alpha_test.exs:10",
            "test/parser_test.exs:22",
        ]))
    );
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in [
        "one-pass",
        "no-match",
        "no-match.excluded",
        "build-error",
        "killed/plain",
        "killed/trace",
    ] {
        assert_eq!(fixture_failed("mix-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for adapter in [
        "cargo-test",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "swift-test",
        "ctest",
    ] {
        assert_eq!(fixture_failed(adapter, "one-fail"), None, "{adapter}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("mix-test", "failed/two-failures");
    let inflated = stdout.replace("4 failures", "5 failures");
    assert_ne!(inflated, stdout);
    let out = RunOutput {
        stdout: &inflated,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&out), None);

    let missing_location = "\
  1) test setup boom (SetupTest)
     ** (RuntimeError) boom

Finished in 0.02 seconds
1 test, 1 failure
";
    let missing_out = RunOutput {
        stdout: missing_location,
        stderr: "",
        exit_code: Some(2),
    };
    assert_eq!(ADAPTER.failed_tests(&missing_out), None);

    let shared_location = "\
  1) test first (SharedTest)
     test/shared_test.exs:10
     Assertion failed

  2) test second (SharedTest)
     test/shared_test.exs:10
     Assertion failed

Finished in 0.02 seconds
2 tests, 2 failures
";
    let shared_out = RunOutput {
        stdout: shared_location,
        stderr: "",
        exit_code: Some(2),
    };
    assert_eq!(ADAPTER.failed_tests(&shared_out), None);
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("mix test"),
            &strings(&[
                "test/a_test.exs:10",
                "test/b_test.exs:5",
                "test/a_test.exs:22",
            ]),
        ),
        Some(words("mix test test/a_test.exs:10:22 test/b_test.exs:5"))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("mix test --trace test/a_test.exs test/b_test.exs --seed 0"),
            &strings(&["test/a_test.exs:10"]),
        ),
        Some(words("mix test --trace --seed 0 test/a_test.exs:10"))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("env MIX_ENV=test mix test"),
            &strings(&["test/a_test.exs:10"]),
        ),
        Some(words("env MIX_ENV=test mix test test/a_test.exs:10"))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("mix test --only slow"),
            &strings(&["test/a_test.exs:10"]),
        ),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("mix test --max-failures 1"),
            &strings(&["test/a_test.exs:10"]),
        ),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test"), &strings(&["not a location"])),
        None
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("mix test"),
            &strings(&["test/it's [x] (y) + z_test.exs:5"]),
        ),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test"), &strings(&["test/a+b_test.exs:5"])),
        Some(strings(&["mix", "test", "test/a+b_test.exs:5"]))
    );
}

#[test]
fn a_selection_it_cannot_merge_gives_none() {
    let failed = strings(&["test/a_test.exs:10"]);
    for command in [
        "mix test --only slow",
        "mix test --include slow",
        "mix test --exclude slow",
        "mix test --failed",
        "mix test --stale",
        "mix test -- test/a_test.exs",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &failed),
            None,
            "{command}"
        );
    }
    assert_eq!(ADAPTER.failed_only_argv(&words("mix test"), &[]), None);
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test"), &strings(&["test/a_test.exs:10\n"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test"), &strings(&["test/a\0_test.exs:10"])),
        None
    );
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let failed = strings(&["test/a_test.exs:10"]);
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test --max-failures 1"), &failed),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test --max-failures=3"), &failed),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("mix test --max-cases 1"), &failed),
        Some(words("mix test --max-cases 1 test/a_test.exs:10"))
    );

    let (stdout, stderr, exit_code) = load("mix-test", "failed/two-failures");
    let whole = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    let names = ADAPTER.failed_tests(&whole).expect("four failed tests");
    let argv = words("mix test");
    assert!(ADAPTER.names_every_failure(&argv, &whole, &names));

    let aborted_stdout = stdout.replace(
        "Finished in",
        "--max-failures reached, aborting test suite\nFinished in",
    );
    let aborted = RunOutput {
        stdout: &aborted_stdout,
        stderr: &stderr,
        exit_code,
    };
    assert!(!ADAPTER.names_every_failure(&argv, &aborted, &names));
}

/// An umbrella run whose first app fails one test, followed by `second_app`.
fn umbrella(second_app: &str) -> Option<Vec<String>> {
    let stdout = format!(
        "==> alpha\nRunning ExUnit with seed: 1, max_cases: 4\n\n\
         \x20 1) test alpha fails (AlphaTest)\n     test/alpha_test.exs:10\n\n\
         Finished in 0.02 seconds\n1 test, 1 failure\n\n==> beta\n{second_app}"
    );
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: "",
        exit_code: Some(2),
    })
}

#[test]
fn an_umbrella_app_that_did_not_finish_its_tests_names_none() {
    assert_eq!(
        umbrella(""),
        Some(strings(&["test/alpha_test.exs:10"])),
        "the first app alone"
    );
    for second_app in [
        "== Compilation error in file test/beta_test.exs ==\n** (CompileError) boom\n",
        "** (Mix) Could not start application beta\n",
        "Running ExUnit with seed: 1, max_cases: 4\n\n..",
        "Finished in 0.02 seconds\n1 test, 0 failures, 1 invalid\n",
    ] {
        assert_eq!(umbrella(second_app), None, "{second_app}");
    }
}

#[test]
fn a_partitioned_command_is_not_narrowed() {
    let failed = strings(&["test/a_test.exs:10"]);
    for command in ["mix test --partitions 4", "mix test --partitions=4"] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &failed),
            None,
            "{command}"
        );
    }
}

#[test]
fn option_values_are_kept_and_switches_take_none() {
    let failed = strings(&["test/a_test.exs:10"]);
    for (command, expected) in [
        (
            "mix test --cover --export-coverage default",
            "mix test --cover --export-coverage default test/a_test.exs:10",
        ),
        (
            "mix test --slowest-modules 3 --max-requires 2",
            "mix test --slowest-modules 3 --max-requires 2 test/a_test.exs:10",
        ),
        (
            "mix test --color test/b_test.exs",
            "mix test --color test/a_test.exs:10",
        ),
        (
            "mix test --no-color --warnings-as-errors test/b_test.exs",
            "mix test --no-color --warnings-as-errors test/a_test.exs:10",
        ),
        (
            "mix test --unknown=1 test/b_test.exs",
            "mix test --unknown=1 test/a_test.exs:10",
        ),
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &failed),
            Some(words(expected)),
            "{command}"
        );
    }
    for command in ["mix test --unknown value", "mix test --name-pattern foo"] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &failed),
            None,
            "{command}"
        );
    }
}

#[test]
fn a_total_with_skipped_or_excluded_tests_is_read() {
    for total in [
        "3 tests, 1 failure, 1 skipped",
        "4 tests, 1 failure, 1 excluded, 1 skipped",
        "4 tests, 1 failure, 1 skipped, 1 excluded",
    ] {
        let stdout = format!(
            "Running ExUnit with seed: 1, max_cases: 4\n\n  1) test adds (AlphaTest)\n     \
             test/alpha_test.exs:10\n\nFinished in 0.02 seconds\n{total}\n"
        );
        let out = RunOutput {
            stdout: &stdout,
            stderr: "",
            exit_code: Some(2),
        };
        let summary = ADAPTER.parse(&out);
        assert_eq!(
            (summary.executed, summary.failed),
            (Some(2), Some(1)),
            "{total}"
        );
        assert_eq!(
            ADAPTER.failed_tests(&out),
            Some(strings(&["test/alpha_test.exs:10"])),
            "{total}"
        );
    }
}

/// An invalid test did not pass: it counts as a failure, which no name covers,
/// so nothing is narrowed.
#[test]
fn invalid_tests_count_as_failures_and_name_none() {
    let stdout = "Running ExUnit with seed: 1, max_cases: 4\n\n\
                  Finished in 0.02 seconds\n2 tests, 0 failures, 2 invalid\n";
    let out = RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(2),
    };
    let summary = ADAPTER.parse(&out);
    assert_eq!((summary.executed, summary.failed), (Some(2), Some(2)));
    assert_eq!(ADAPTER.failed_tests(&out), None);
}
