use regex::Regex;

use super::super::ADAPTER;
use crate::testrun::command::regex_literal;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, TestRunnerAdapter};

fn failed_of(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

const FORMS_FAILED: &[&str] = &[
    "outer inner deep fails",
    "name with spaces (parens) [brackets] + * ? and a ' quote",
    "throws outside an assertion",
    "async error",
    "times out",
];

const PATTERN_FAILED: &[&str] = &[
    "pipe a|b fails",
    "curly {x} {1,2} fails",
    "dollar $HOME and ^caret fails",
    r#"backslash \d and "quotes" fails"#,
    "unicode naïve ✓ fails",
    "beta_fails",
];

#[test]
fn a_failing_fixture_names_its_failed_tests() {
    let cases: &[(&str, &[&str])] = &[
        ("one-fail", &["beta_fails"]),
        ("one-fail.nocolor", &["beta_fails"]),
        ("suite", &["beta_fails"]),
        ("suite.nocolor", &["beta_fails"]),
        ("failed/forms-compact", FORMS_FAILED),
        ("failed/forms-expanded", FORMS_FAILED),
        ("failed/pattern-compact", PATTERN_FAILED),
        (
            "failed/widget-compact",
            &["label widget shows a missing label"],
        ),
        (
            "failed/two-files-compact",
            &["beta_fails", "label widget shows a missing label"],
        ),
    ];
    for (scenario, expected) in cases {
        assert_eq!(
            failed_of("flutter-test", scenario),
            Some(strings(expected)),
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
        assert_eq!(failed_of("flutter-test", scenario), None, "{scenario}");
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
        assert_eq!(failed_of("flutter-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for foreign in ["cargo-test", "go-test", "pytest", "vitest", "jest", "ctest"] {
        assert_eq!(failed_of(foreign, "one-fail"), None, "{foreign}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("flutter-test", "failed/forms-compact");
    let marker = "To run this test again:";
    let last_start = stdout.rfind(marker).expect("forms-compact has rerun lines");
    let line_end = stdout[last_start..]
        .find('\n')
        .map_or(stdout.len(), |offset| last_start + offset + 1);
    let dropped = format!("{}{}", &stdout[..last_start], &stdout[line_end..]);
    let dropped_out = RunOutput {
        stdout: &dropped,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&dropped_out), None);

    let extra = stdout[last_start..line_end].replace("times out", "extra phantom test");
    let duplicated = format!("{}{extra}{}", &stdout[..line_end], &stdout[line_end..]);
    let duplicated_out = RunOutput {
        stdout: &duplicated,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&duplicated_out), None);
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("flutter test test/forms_test.dart"),
            &strings(&["outer inner deep fails", "times out"]),
        ),
        Some(strings(&[
            "flutter",
            "test",
            "test/forms_test.dart",
            "--name",
            "^(outer inner deep fails|times out)$",
        ]))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("flutter test --no-pub --name slow -j1"),
            &strings(&["beta_fails"]),
        ),
        Some(strings(&[
            "flutter",
            "test",
            "--no-pub",
            "--name",
            "slow",
            "-j1",
            "--name",
            "^(beta_fails)$",
        ]))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("env CI=1 flutter test test/a_test.dart"),
            &strings(&["a|b"]),
        ),
        Some(strings(&[
            "env",
            "CI=1",
            "flutter",
            "test",
            "test/a_test.dart",
            "--name",
            r"^(a\|b)$",
        ]))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("flutter test -- x"), &strings(&["t"])),
        None
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let mut names = strings(PATTERN_FAILED);
    names.extend(strings(&["a.b", "c(d)", "e?f"]));
    let expected_pattern = format!(
        "^({})$",
        names
            .iter()
            .map(|name| regex_literal(name))
            .collect::<Vec<_>>()
            .join("|")
    );
    let narrowed = ADAPTER
        .failed_only_argv(&words("flutter test"), &names)
        .expect("narrowed argv");
    assert_eq!(narrowed.last(), Some(&expected_pattern));

    let regex = Regex::new(&expected_pattern).expect("valid dart-compatible regex");
    for name in &names {
        assert!(regex.is_match(name), "pattern should match {name:?}");
    }
    for non_match in ["beta_fails_extra", "pipe a", "beta", "axb"] {
        assert!(
            !regex.is_match(non_match),
            "pattern must not match {non_match:?}"
        );
    }
}

#[test]
fn a_selection_it_cannot_merge_gives_none() {
    assert_eq!(
        ADAPTER.failed_only_argv(&words("flutter test -- x"), &strings(&["t"])),
        None
    );
    assert_eq!(ADAPTER.failed_only_argv(&words("flutter test"), &[]), None);
    assert_eq!(
        ADAPTER.failed_only_argv(&words("flutter test"), &strings(&["a\nb"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("flutter test"), &strings(&["a\0b"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("dart test"), &strings(&["beta_fails"])),
        None
    );
}

fn failed_in(stdout: &str) -> Option<Vec<String>> {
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
        let (stdout, _, _) = load("flutter-test", scenario);
        let end = stdout.find("Some tests failed.").expect("closing line");
        let cut = stdout[..end].rfind(['\r', '\n']).expect("line start");
        assert_eq!(failed_in(&stdout[..cut]), None, "{scenario}");
    }
}

#[test]
fn a_top_level_set_up_or_tear_down_failure_names_none() {
    for hook in ["(setUpAll)", "(tearDownAll)"] {
        let progress =
            format!("00:00 +0 -1: {hook} [E]\n  boom\n00:00 +0 -1: Some tests failed.\n");
        assert_eq!(failed_in(&progress), None, "{hook}");
        let rerun = format!(
            "To run this test again: dart test a_test.dart -p vm --plain-name '{hook}'\n\
             00:00 +0 -1: Some tests failed.\n"
        );
        assert_eq!(failed_in(&rerun), None, "{hook}");
    }
}

#[test]
fn a_platform_prefixed_name_names_none() {
    let stdout = "00:00 +0 -1: [VM, Kernel] beta [E]\n  boom\n00:00 +0 -1: Some tests failed.\n";
    assert_eq!(failed_in(stdout), None);
}

#[test]
fn a_sharded_command_is_not_narrowed() {
    for command in [
        "flutter test --total-shards 2 --shard-index 0",
        "flutter test --total-shards=2 --shard-index=1",
        "flutter test --shard-index=0",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &strings(&["t"])),
            None,
            "{command}"
        );
    }
}

/// The shared compact reporter prints `+passed ~skipped -failed`.
#[test]
fn a_skipped_test_does_not_disturb_the_counts() {
    for (counts, executed) in [("+2 ~1 -1", 3), ("+0 ~1 -1", 1)] {
        let stdout = format!(
            "00:00 {counts}: gamma fails [E]\n  boom\n00:00 {counts}: Some tests failed.\n"
        );
        let out = RunOutput {
            stdout: &stdout,
            stderr: "",
            exit_code: Some(1),
        };
        let summary = ADAPTER.parse(&out);
        assert_eq!(
            (summary.executed, summary.failed, summary.skipped),
            (Some(executed), Some(1), Some(1)),
            "{counts}"
        );
        assert_eq!(
            ADAPTER.failed_tests(&out),
            Some(strings(&["gamma fails"])),
            "{counts}"
        );
    }
}

/// The summary counts are also read with the failures before the skips.
#[test]
fn counts_are_read_in_either_order() {
    let summary = ADAPTER.parse(&RunOutput {
        stdout: "00:00 +2 -1 ~1: Some tests failed.\n",
        stderr: "",
        exit_code: Some(1),
    });
    assert_eq!(
        (summary.executed, summary.failed, summary.skipped),
        (Some(3), Some(1), Some(1))
    );
}
