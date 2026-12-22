use super::super::ADAPTER;
use crate::testrun::command::regex_literal;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, TestRunnerAdapter};

const FORMS_EXPECTED: &[&str] = &[
    "outer inner deep fails",
    "name with spaces (parens) [brackets] + * ? and a ' quote",
    "throws outside an assertion",
    "async error",
    "times out",
];

const PATTERN_EXPECTED: &[&str] = &[
    "pipe a|b fails",
    "curly {x} {1,2} fails",
    "dollar $HOME and ^caret fails",
    r#"backslash \d and "quotes" fails"#,
    "unicode naïve ✓ fails",
    "beta_fails",
];

const TWO_FILES_EXPECTED: &[&str] = &[
    "beta_fails",
    "outer inner deep fails",
    "name with spaces (parens) [brackets] + * ? and a ' quote",
    "throws outside an assertion",
    "async error",
    "times out",
];

fn failed_from(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn a_failing_fixture_names_its_failed_tests() {
    let cases = [
        ("failed/forms-compact", FORMS_EXPECTED),
        ("failed/forms-expanded", FORMS_EXPECTED),
        ("failed/pattern-compact", PATTERN_EXPECTED),
        ("failed/two-files-compact", TWO_FILES_EXPECTED),
        ("one-fail", &["beta_fails"][..]),
        ("one-fail.nocolor", &["beta_fails"][..]),
        ("suite", &["beta_fails"][..]),
        ("suite.nocolor", &["beta_fails"][..]),
    ];
    for (scenario, expected) in cases {
        assert_eq!(
            failed_from("dart-test", scenario),
            Some(names(expected)),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in [
        "one-pass",
        "one-pass.nocolor",
        "no-match",
        "no-match.nocolor",
        "build-error",
    ] {
        assert_eq!(failed_from("dart-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_run_with_no_count_or_an_unselectable_failure_names_none() {
    for scenario in [
        "failed/forms-failures-only",
        "failed/forms-github",
        "failed/forms-json",
        "failed/setup-fails",
        "failed/load-and-test-fail",
        "failed/two-files-expanded",
    ] {
        assert_eq!(failed_from("dart-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for adapter in ["cargo-test", "go-test", "pytest", "vitest", "jest", "ctest"] {
        assert_eq!(failed_from(adapter, "one-fail"), None, "{adapter}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("dart-test", "failed/forms-compact");
    let lines: Vec<&str> = stdout.split_inclusive('\n').collect();
    let last_rerun = lines
        .iter()
        .rposition(|line| line.contains("To run this test again:"))
        .expect("rerun line in forms-compact");

    let missing_last: String = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (index != last_rerun).then_some(*line))
        .collect();
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &missing_last,
            stderr: &stderr,
            exit_code,
        }),
        None
    );

    let extra_line = lines[last_rerun].replace("'times out'", "'extra_failed_test'");
    let duplicated = format!("{stdout}\n{extra_line}");
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &duplicated,
            stderr: &stderr,
            exit_code,
        }),
        None
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    let cases = [
        (
            "dart test test/forms_test.dart",
            &["outer inner deep fails", "times out"][..],
            Some(vec![
                "dart",
                "test",
                "test/forms_test.dart",
                "--name",
                "^(outer inner deep fails|times out)$",
            ]),
        ),
        (
            "dart test --name slow -j1",
            &["beta_fails"][..],
            Some(vec![
                "dart",
                "test",
                "--name",
                "slow",
                "-j1",
                "--name",
                "^(beta_fails)$",
            ]),
        ),
        (
            "dart run test test/a_test.dart",
            &["a|b"][..],
            Some(vec![
                "dart",
                "run",
                "test",
                "test/a_test.dart",
                "--name",
                r"^(a\|b)$",
            ]),
        ),
        ("dart test -- x", &["t"][..], None),
    ];
    for (command, failed, expected) in cases {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &names(failed)),
            expected.map(|items| names(&items)),
            "{command}"
        );
    }
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let mut targets: Vec<&str> = PATTERN_EXPECTED.to_vec();
    targets.extend(["a.b", "c(d)", "e?f"]);
    let narrowed = ADAPTER
        .failed_only_argv(&words("dart test"), &names(&targets))
        .expect("narrowed argv");
    let expected_pattern = format!(
        "^({})$",
        targets
            .iter()
            .map(|name| regex_literal(name))
            .collect::<Vec<_>>()
            .join("|")
    );
    assert_eq!(
        narrowed.last().map(String::as_str),
        Some(expected_pattern.as_str())
    );

    let regex = regex::Regex::new(&expected_pattern).expect("valid pattern");
    for name in &targets {
        assert!(regex.is_match(name), "pattern did not match {name:?}");
    }
    for sibling in ["beta_fails_extra", "pipe a", "beta"] {
        assert!(!regex.is_match(sibling), "pattern matched {sibling:?}");
    }
}

#[test]
fn a_selection_it_cannot_merge_gives_none() {
    assert_eq!(
        ADAPTER.failed_only_argv(&words("dart test -- x"), &names(&["t"])),
        None
    );
    assert_eq!(ADAPTER.failed_only_argv(&words("dart test"), &[]), None);
    assert_eq!(
        ADAPTER.failed_only_argv(&words("dart test"), &names(&["a\nb"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("dart test"), &names(&["a\0b"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("flutter test"), &names(&["t"])),
        None
    );
}

fn failed_of(stdout: &str) -> Option<Vec<String>> {
    ADAPTER.failed_tests(&RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(1),
    })
}

/// A test that ends the process leaves the cumulative counters and the
/// failures printed so far, without the closing line.
#[test]
fn a_run_that_stops_before_its_end_names_none() {
    for scenario in ["failed/forms-compact", "failed/forms-expanded"] {
        let (stdout, _, _) = load("dart-test", scenario);
        let end = stdout.find("Some tests failed.").expect("closing line");
        let cut = stdout[..end].rfind(['\r', '\n']).expect("line start");
        assert_eq!(failed_of(&stdout[..cut]), None, "{scenario}");
    }
}

#[test]
fn a_top_level_set_up_or_tear_down_failure_names_none() {
    for hook in ["(setUpAll)", "(tearDownAll)"] {
        let progress =
            format!("00:00 +0 -1: {hook} [E]\n  boom\n00:00 +0 -1: Some tests failed.\n");
        assert_eq!(failed_of(&progress), None, "{hook}");
        let rerun = format!(
            "To run this test again: dart test a_test.dart -p vm --plain-name '{hook}'\n\
             00:00 +0 -1: Some tests failed.\n"
        );
        assert_eq!(failed_of(&rerun), None, "{hook}");
    }
}

#[test]
fn a_platform_prefixed_name_names_none() {
    let stdout = "00:00 +0 -1: [VM, Kernel] beta [E]\n  boom\n00:00 +0 -1: Some tests failed.\n";
    assert_eq!(failed_of(stdout), None);
}

#[test]
fn a_sharded_command_is_not_narrowed() {
    for command in [
        "dart test --total-shards 2 --shard-index 0",
        "dart test --total-shards=2 --shard-index=1",
        "dart test --shard-index=0",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &names(&["t"])),
            None,
            "{command}"
        );
    }
}

/// The compact reporter prints `+passed ~skipped -failed`.
#[test]
fn a_skipped_test_does_not_disturb_the_counts() {
    for (scenario, executed) in [("skipped/skip-and-fail", 3), ("skipped/skip-only-fail", 1)] {
        let (stdout, stderr, exit_code) = load("dart-test", scenario);
        let out = RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code,
        };
        let summary = ADAPTER.parse(&out);
        assert_eq!(
            (summary.executed, summary.failed, summary.skipped),
            (Some(executed), Some(1), Some(1)),
            "{scenario}"
        );
        assert_eq!(
            ADAPTER.failed_tests(&out),
            Some(vec!["gamma fails".to_string()]),
            "{scenario}"
        );
    }
}
