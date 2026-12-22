use super::*;
use crate::testrun::fixture_support::{load, words};

fn fixture_failures(runner: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(runner, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn tap_output(stdout: &str) -> RunOutput<'_> {
    RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(1),
    }
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let beta = &["beta_fails"][..];
    let multi = &["two_fails", "four_fails", "five_throws"][..];
    let describe = &["deep_fails", "shallow_fails"][..];
    for (scenario, names) in [
        ("one-fail", beta),
        ("one-fail.nocolor", beta),
        ("suite", beta),
        ("suite.nocolor", beta),
        ("failed/error", &["boom_throws"]),
        ("failed/multi", multi),
        ("failed/spec", multi),
        (
            "failed/pattern",
            &["adds (2 + 2) [x] $1 ^a|b.c*", "has a \"quote\" and an it's"],
        ),
        ("failed/describe", describe),
        ("failed/describe-spec", describe),
    ] {
        assert_eq!(
            fixture_failures("node-test", scenario),
            Some(names.iter().map(|name| name.to_string()).collect()),
            "{scenario}"
        );
    }
}

#[test]
fn a_suite_a_subtest_parent_a_file_or_an_escaped_name_names_nothing() {
    for scenario in [
        "failed/nested",
        "failed/spec-nested",
        "failed/escapes",
        "failed/load-error",
        "failed/junit",
        "failed/dot",
    ] {
        assert_eq!(fixture_failures("node-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_passing_or_unselected_run_names_nothing() {
    for scenario in [
        "one-pass",
        "no-match",
        "killed/plain",
        "failed/selected-subtest",
    ] {
        assert_eq!(fixture_failures("node-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_count_mismatch_gives_none() {
    let (stdout, stderr, exit_code) = load("node-test", "failed/multi");
    let stdout = stdout.replace("# fail 3", "# fail 2");
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code,
        }),
        None
    );
}

#[test]
fn a_todo_failure_is_not_a_failed_test() {
    let todo = "TAP version 13\nnot ok 1 - t # TODO\n  ---\n  type: 'test'\n  ...\n";
    let only_todo = format!("{todo}# tests 1\n# fail 0\n");
    assert_eq!(ADAPTER.failed_tests(&tap_output(&only_todo)), None);

    let mixed =
        format!("{todo}not ok 2 - fails\n  ---\n  type: 'test'\n  ...\n# tests 2\n# fail 1\n");
    assert_eq!(
        ADAPTER.failed_tests(&tap_output(&mixed)),
        Some(vec!["fails".into()])
    );
}

#[test]
fn narrowing_puts_the_flags_right_after_test_and_keeps_the_rest() {
    assert_eq!(
        ADAPTER.failed_only_argv(&words("node --test fixture.test.js"), &words("beta_fails")),
        Some(words(
            "node --test --test-reporter=tap --test-name-pattern=^beta_fails$ fixture.test.js"
        ))
    );
    let argv = words("node --import ./setup.mjs --test --test-reporter=tap a.test.js");
    let expected = [
        "node",
        "--import",
        "./setup.mjs",
        "--test",
        "--test-name-pattern=^x$",
        "--test-name-pattern=^y z$",
        "--test-reporter=tap",
        "a.test.js",
    ]
    .map(String::from);
    assert_eq!(
        ADAPTER.failed_only_argv(&argv, &["x".into(), "y z".into()]),
        Some(expected.to_vec())
    );
    let mut wrapped = words("env MODE=ci uv run bundle exec bunx");
    let mut wrapped_expected = wrapped.clone();
    wrapped.extend(argv);
    wrapped_expected.extend(expected);
    assert_eq!(
        ADAPTER.failed_only_argv(&wrapped, &["x".into(), "y z".into()]),
        Some(wrapped_expected)
    );
}

#[test]
fn existing_selections_and_invalid_names_are_not_narrowed() {
    for command in [
        "node --test --test-name-pattern=a f.js",
        "node --test --test-name-pattern a f.js",
        "node --test --test-only f.js",
        "node --watch --test f.js",
        "node f.js",
        "echo node --test f.js",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &words("x")),
            None,
            "{command}"
        );
    }
    let argv = words("node --test f.js");
    assert_eq!(ADAPTER.failed_only_argv(&argv, &[]), None);
    for name in ["a\\b", "a\nb", "a\rb", "a\0b"] {
        assert_eq!(ADAPTER.failed_only_argv(&argv, &[name.into()]), None);
    }
}

#[test]
fn a_reporter_that_hides_an_empty_selection_is_not_narrowed() {
    let failed = words("x");
    for command in [
        "node --test --test-reporter=spec a.test.js",
        "node --test --test-reporter dot a.test.js",
        "node --test --test-reporter=tap --test-reporter=spec a.test.js",
        "node --test --test-reporter tap --test-reporter-destination=stdout a.test.js",
        "node --test a.test.js --test-reporter",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &failed),
            None,
            "{command}"
        );
    }
    assert_eq!(
        ADAPTER.failed_only_argv(&words("node --test a.test.js"), &failed),
        Some(words(
            "node --test --test-reporter=tap --test-name-pattern=^x$ a.test.js"
        ))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("node --test --test-reporter tap a.test.js"), &failed),
        Some(words(
            "node --test --test-name-pattern=^x$ --test-reporter tap a.test.js"
        ))
    );
    let (stdout, stderr, exit_code) = load("node-test", "failed/selected-subtest");
    let spec = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    let tap = RunOutput {
        stdout: "TAP version 13\n1..0\n# tests 1\n# pass 1\n# fail 0\n",
        stderr: "",
        exit_code: Some(0),
    };
    assert_eq!(ADAPTER.parse(&tap).executed, Some(0));
    assert_eq!(ADAPTER.parse(&spec).executed, Some(1));
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let argv = words("node --test names.test.js");
    for (name, pattern_word) in [
        (
            "adds (2 + 2) [x] $1 ^a|b.c*",
            r"--test-name-pattern=^adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*$",
        ),
        ("a.b", r"--test-name-pattern=^a\.b$"),
    ] {
        let narrowed = ADAPTER
            .failed_only_argv(&argv, &[name.into()])
            .expect("narrowable test name");
        assert_eq!(narrowed[3], pattern_word);
        let selector = pattern(narrowed[3].strip_prefix("--test-name-pattern=").unwrap());
        assert!(selector.is_match(name));
        assert!(!selector.is_match(&format!("{name} suffix")));
        assert!(!selector.is_match("axb"));
    }
}

#[test]
fn a_failed_suite_hook_names_nothing() {
    for failure in ["failureType: 'hookFailed'", "error: 'boom'"] {
        let stdout = format!(
            "TAP version 13\n\
             not ok 1 - beta_fails\n  ---\n  type: 'test'\n  \
             failureType: 'testCodeFailure'\n  ...\n\
             not ok 2 - other\n  ---\n  type: 'suite'\n  {failure}\n  ...\n\
             # tests 2\n# pass 0\n# fail 1\n"
        );
        assert_eq!(
            ADAPTER.failed_tests(&tap_output(&stdout)),
            None,
            "{failure}"
        );
    }
}

#[test]
fn a_typescript_module_load_failure_names_nothing() {
    for file in ["broken.test.mts", "broken.test.cts"] {
        let stdout = format!(
            "ℹ tests 1\nℹ pass 0\nℹ fail 1\n\n✖ failing tests:\n\n\
             test at {file}:1:1\n✖ {file} (41.2ms)\n  'test failed'\n"
        );
        assert_eq!(ADAPTER.failed_tests(&tap_output(&stdout)), None, "{file}");
    }
}

#[test]
fn trailing_space_in_a_title_is_kept() {
    let tap = "TAP version 13\nnot ok 1 - adds \n  ---\n  type: 'test'\n  \
               failureType: 'testCodeFailure'\n  ...\n# tests 1\n# pass 0\n# fail 1\n";
    let spec = "ℹ tests 1\nℹ pass 0\nℹ fail 1\n\n✖ failing tests:\n\n✖ adds  (0.5ms)\n";
    for stdout in [tap, spec] {
        assert_eq!(
            ADAPTER.failed_tests(&tap_output(stdout)),
            Some(vec!["adds ".to_string()]),
            "{stdout}"
        );
    }
}

#[test]
fn node_ignores_other_runners_failures() {
    for runner in [
        "cargo-test",
        "cargo-nextest",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "bun-test",
        "mocha",
        "minitest",
        "rspec",
        "unittest",
    ] {
        for scenario in ["one-fail", "suite"] {
            assert_eq!(
                fixture_failures(runner, scenario),
                None,
                "{runner}/{scenario}"
            );
        }
    }
}
