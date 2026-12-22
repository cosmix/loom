use super::*;
use crate::testrun::fixture_support::{load, words};

fn failed_of(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    let out = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    ADAPTER.failed_tests(&out)
}

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

const FAILING_CASES: &[(&str, &[&str])] = &[
    ("one-fail", &["FixtureTest#test_beta_fails"]),
    ("suite", &["FixtureTest#test_beta_fails"]),
    ("failed/error", &["ErrorTest#test_boom_raises"]),
    (
        "failed/multi",
        &[
            "MultiTest#test_five_raises",
            "MultiTest#test_four_fails",
            "MultiTest#test_two_fails",
        ],
    ),
    (
        "failed/verbose",
        &[
            "MultiTest#test_five_raises",
            "MultiTest#test_two_fails",
            "MultiTest#test_four_fails",
        ],
    ),
    (
        "failed/nested",
        &[
            "Widget::when nested#test_0001_also fails",
            "Outer::InnerTest#test_deep_fails",
            "Widget#test_0001_rejects an invalid value",
        ],
    ),
    (
        "failed/pattern",
        &[
            "Names (spec)#test_0001_adds (2 + 2) [x] $1 ^a|b.c* and has \"quotes\"",
            "NamesTest#test_adds (2 + 2) [x] $1 ^a|b.c*",
        ],
    ),
    (
        "failed/selected-multi",
        &["MultiTest#test_five_raises", "MultiTest#test_two_fails"],
    ),
    (
        "failed/selected-pattern",
        &["NamesTest#test_adds (2 + 2) [x] $1 ^a|b.c*"],
    ),
    (
        "failed/selected-spec",
        &[
            "Widget#test_0001_rejects an invalid value",
            "Widget::when nested#test_0001_also fails",
        ],
    ),
    (
        "failed/selected-spec-pattern",
        &["Names (spec)#test_0001_adds (2 + 2) [x] $1 ^a|b.c* and has \"quotes\""],
    ),
    ("failed/selected-method-only", &["MultiTest#test_two_fails"]),
];

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    for (scenario, expected) in FAILING_CASES {
        assert_eq!(
            failed_of("minitest", scenario),
            Some(owned(expected)),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_or_load_failure_names_nothing() {
    for scenario in [
        "one-pass",
        "no-match",
        "killed/plain",
        "killed/verbose",
        "failed/load-error",
    ] {
        assert_eq!(failed_of("minitest", scenario), None, "{scenario}");
    }
}

#[test]
fn a_count_mismatch_gives_none() {
    let (stdout, stderr, exit_code) = load("minitest", "failed/multi");
    assert!(stdout.contains("2 failures, 1 errors"));
    let tampered = stdout.replace("2 failures, 1 errors", "1 failures, 1 errors");
    let out = RunOutput {
        stdout: &tampered,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&out), None);
}

#[test]
fn a_skip_is_not_a_failure() {
    let (stdout, stderr, exit_code) = load("minitest", "failed/verbose");
    assert!(stdout.contains("Skipped:"));
    assert!(stdout.contains("MultiTest#test_six_skips"));
    let out = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    let names = ADAPTER
        .failed_tests(&out)
        .expect("verbose run has failures");
    assert_eq!(names.len(), 3);
    assert!(!names.iter().any(|name| name.contains("test_six_skips")));
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    let multi = ADAPTER.failed_only_argv(
        &words("ruby -Itest test/multi_test.rb"),
        &owned(&["MultiTest#test_two_fails", "MultiTest#test_five_raises"]),
    );
    assert_eq!(
        multi,
        Some(owned(&[
            "ruby",
            "-Itest",
            "test/multi_test.rb",
            "-n",
            "/^(?:MultiTest#test_two_fails|MultiTest#test_five_raises)$/",
        ]))
    );

    let bundled = ADAPTER.failed_only_argv(
        &words("bundle exec ruby -Itest test/a_test.rb -v"),
        &owned(&["A#test_x"]),
    );
    assert_eq!(
        bundled,
        Some(owned(&[
            "bundle",
            "exec",
            "ruby",
            "-Itest",
            "test/a_test.rb",
            "-v",
            "-n",
            "/^(?:A#test_x)$/",
        ]))
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let hostile = "NamesTest#test_adds (2 + 2) [x] $1 ^a|b.c*";
    let narrowed = ADAPTER
        .failed_only_argv(&words("ruby -Itest test/names_test.rb"), &owned(&[hostile]))
        .expect("narrowed hostile name");
    let selector = narrowed.last().expect("pattern word");
    assert_eq!(
        selector,
        r"/^(?:NamesTest#test_adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*)$/"
    );
    let inner = selector
        .strip_prefix('/')
        .unwrap()
        .strip_suffix('/')
        .unwrap();
    let re = Regex::new(inner).expect("valid regex");
    assert!(re.is_match(hostile));
    assert!(!re.is_match("NamesTest#test_adds (2 + 2) [x] $1 ^a|bXc*"));
    assert!(!re.is_match(&format!("{hostile} extra")));

    let dotted = ADAPTER
        .failed_only_argv(&words("ruby -Itest test/a_test.rb"), &owned(&["A#b.c"]))
        .expect("narrowed dotted name");
    assert_eq!(dotted.last().map(String::as_str), Some(r"/^(?:A#b\.c)$/"));
    let dot_re = Regex::new(r"^(?:A#b\.c)$").expect("valid regex");
    assert!(dot_re.is_match("A#b.c"));
    assert!(!dot_re.is_match("A#bXc"));
}

#[test]
fn rake_rails_and_existing_filters_give_none() {
    let one = owned(&["A#test_x"]);
    for command in [
        "rake test",
        "bundle exec rake test",
        "rails test",
        "bin/rails test",
        "ruby -Itest f_test.rb -n x",
        "ruby -Itest f_test.rb -nx",
        "ruby -Itest f_test.rb --name x",
        "ruby -Itest f_test.rb --name=x",
        "TESTOPTS=-v ruby -Itest f_test.rb",
        "TEST=test/a_test.rb ruby -Itest f_test.rb",
        "x",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &one),
            None,
            "{command}"
        );
    }
    let plain = words("ruby -Itest f_test.rb");
    assert_eq!(ADAPTER.failed_only_argv(&plain, &[]), None);
    assert_eq!(ADAPTER.failed_only_argv(&plain, &owned(&["A#a\nb"])), None);
    assert_eq!(ADAPTER.failed_only_argv(&plain, &owned(&["A#a\0b"])), None);
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let one = owned(&["ATest#test_x"]);
    assert!(ADAPTER
        .failed_only_argv(&words("ruby -Itest test/a_test.rb"), &one)
        .is_some());
    for command in [
        "ruby -Itest test/a_test.rb -f",
        "ruby -Itest test/a_test.rb --fail-fast",
        "ruby -Itest test/a_test.rb --fail-fast=2",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &one),
            None,
            "{command}"
        );
    }
}

#[test]
fn bundled_and_abbreviated_flags_and_a_double_dash_are_not_narrowed() {
    let one = owned(&["ATest#test_x"]);
    for flags in [
        "-vf",
        "-fv",
        "--fail",
        "-vn foo",
        "--na test_b",
        "--nam=test_b",
        "--",
        "-- -v",
    ] {
        let command = format!("ruby -Itest test/a_test.rb {flags}");
        assert_eq!(
            ADAPTER.failed_only_argv(&words(&command), &one),
            None,
            "{command}"
        );
    }
    for command in [
        "ruby -Itest test/a_test.rb -v --seed=3",
        "ruby -I test -Ilib/fn test/a_test.rb",
    ] {
        assert!(
            ADAPTER.failed_only_argv(&words(command), &one).is_some(),
            "{command}"
        );
    }
}

#[test]
fn an_error_block_keeps_a_bracketed_suffix_of_the_name() {
    let stdout = "  1) Error:\nNetTest#test_connects [host:80]:\nRuntimeError: x\n\n\
                  2 runs, 1 assertions, 0 failures, 1 errors, 0 skips\n";
    let out = RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(1),
    };
    assert_eq!(
        ADAPTER.failed_tests(&out),
        Some(owned(&["NetTest#test_connects [host:80]"]))
    );
}

#[test]
fn minitest_ignores_other_runners_failures() {
    let others = [
        "cargo-test",
        "cargo-nextest",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "bun-test",
        "mocha",
        "node-test",
        "rspec",
        "unittest",
    ];
    for adapter in others {
        for scenario in ["one-fail", "suite"] {
            assert_eq!(failed_of(adapter, scenario), None, "{adapter}/{scenario}");
        }
    }
}

/// An interrupted run still prints a trailer whose counts agree with the
/// failures so far, while the tests after them never ran.
#[test]
fn an_interrupted_run_names_none() {
    let stdout = "# Running:\n\nF\n\nFinished in 0.001577s, 634.2135 runs/s.\n\n  1) Failure:\n\
                  ATest#test_a_fails [a_test.rb:4]:\nExpected: 1\n  Actual: 2\n\n\
                  1 runs, 1 assertions, 1 failures, 0 errors, 0 skips\n";
    let out = RunOutput {
        stdout,
        stderr: "Interrupted. Exiting...\n",
        exit_code: Some(1),
    };
    assert_eq!(ADAPTER.failed_tests(&out), None);
}
