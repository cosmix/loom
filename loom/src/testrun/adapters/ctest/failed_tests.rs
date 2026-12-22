use super::super::ADAPTER;
use crate::testrun::command::regex_literal;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, TestRunnerAdapter};

fn fixture_names(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

#[test]
fn a_failing_fixture_names_its_failed_tests() {
    let expected =
        words("beta_fails exits_one crashes runs_too_long never_built dot.fails x+y a|b q[2]");
    for scenario in [
        "failed/forms-plain",
        "failed/forms-output-on-failure",
        "failed/forms-verbose",
        "failed/forms-parallel",
    ] {
        assert_eq!(
            fixture_names("ctest", scenario),
            Some(expected.clone()),
            "{scenario}"
        );
    }
    for scenario in ["one-fail", "suite"] {
        assert_eq!(
            fixture_names("ctest", scenario),
            Some(words("beta_fails")),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in [
        "one-pass",
        "no-match",
        "build-error",
        "killed/plain",
        "killed/parallel",
    ] {
        assert_eq!(fixture_names("ctest", scenario), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for adapter in ["cargo-test", "go-test", "pytest", "vitest", "jest"] {
        assert_eq!(fixture_names(adapter, "one-fail"), None, "{adapter}");
    }

    let out = RunOutput {
        stdout: "13: The following tests FAILED:\n\t13 - printed_by_test (Failed)\n\
                 0% tests passed, 1 tests failed out of 1\n",
        stderr: "",
        exit_code: Some(1),
    };
    assert_eq!(ADAPTER.failed_tests(&out), None);
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("ctest", "failed/forms-plain");
    let (without_last_name, _) = stdout.trim_end().rsplit_once('\n').unwrap();
    let plus_line = stdout
        .lines()
        .find(|line| line.contains(" - x+y "))
        .unwrap();
    let pipe_line = stdout
        .lines()
        .find(|line| line.contains(" - a|b "))
        .unwrap();
    let duplicate = stdout.replace(plus_line, pipe_line);

    for (case, stdout) in [
        ("missing last line", without_last_name),
        ("duplicate name", duplicate.as_str()),
    ] {
        let out = RunOutput {
            stdout,
            stderr: &stderr,
            exit_code,
        };
        assert_eq!(ADAPTER.failed_tests(&out), None, "{case}");
    }
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    for (command, failed, expected) in [
        (
            "ctest --test-dir build --output-on-failure",
            "beta_fails x+y",
            Some(r"ctest --test-dir build --output-on-failure -R ^(beta_fails|x\+y)$"),
        ),
        (
            "ctest -R unit -j4 --test-dir build",
            "a|b",
            Some(r"ctest -j4 --test-dir build -R ^(a\|b)$"),
        ),
        (
            "env CI=1 /usr/bin/ctest -Runit",
            "q[2]",
            Some(r"env CI=1 /usr/bin/ctest -R ^(q\[2\])$"),
        ),
        (
            "ctest --tests-regex first -E slow -L cpp --tests-regex=last -LE integration",
            "dot.fails",
            Some(r"ctest -E slow -L cpp -LE integration -R ^(dot\.fails)$"),
        ),
        ("ctest --rerun-failed", "t", None),
        ("ctest --test-dir build --stop-on-failure", "t", None),
        ("ctest --test-dir build", "", None),
        ("other --test-dir build", "t", None),
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &words(failed)),
            expected.map(words),
            "{command}"
        );
    }

    for name in ["line\nbreak", "nul\0byte"] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words("ctest"), &[name.to_owned()]),
            None
        );
    }
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    for name in [
        "x+y",
        "a|b",
        "q[2]",
        "dot.fails",
        "a.b",
        "c(d)",
        "e{1}",
        "f^g",
        "h$i",
    ] {
        let narrowed = ADAPTER
            .failed_only_argv(&words("ctest"), &[name.to_owned()])
            .unwrap();
        let [_, flag, pattern] = narrowed.as_slice() else {
            panic!("unexpected argv for {name}: {narrowed:?}");
        };
        assert_eq!(flag, "-R");
        assert_eq!(pattern, &format!("^({})$", regex_literal(name)));
        let name_part = &pattern[2..pattern.len() - 2];
        for (previous, character) in name_part.chars().zip(name_part.chars().skip(1)) {
            if "+|[].(){}^$".contains(character) {
                assert_eq!(previous, '\\', "unescaped {character} in {name_part}");
            }
        }
        assert!(!name_part.starts_with(|c| "+|[].(){}^$".contains(c)));
    }
}

#[test]
fn a_selection_it_cannot_merge_gives_none() {
    for args in [
        "--rerun-failed",
        "-I 1,3",
        "-I1,3",
        "--tests-information=1,3",
        "-N",
        "--show-only=json-v1",
    ] {
        let argv = words(&format!("ctest {args}"));
        assert_eq!(ADAPTER.failed_only_argv(&argv, &words("t")), None, "{args}");
    }
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let command = "ctest --test-dir build";
    let failed = words("t");
    for args in [
        "--stop-on-failure",
        "--stop-time 07:00:00",
        "--preset ci",
        "--preset=ci",
    ] {
        let argv = words(&format!("{command} {args}"));
        assert_eq!(ADAPTER.failed_only_argv(&argv, &failed), None, "{args}");
    }
    assert!(ADAPTER.failed_only_argv(&words(command), &failed).is_some());
}

/// A dashboard script may stop early through `STOP_ON_FAILURE`, which the
/// argv does not show.
#[test]
fn a_script_mode_command_is_not_narrowed() {
    let failed = words("t");
    for args in [
        "-S run.cmake",
        "-SP run.cmake",
        "-S,run.cmake,nightly",
        "-SP,run.cmake",
        "--script run.cmake",
    ] {
        let argv = words(&format!("ctest {args}"));
        assert_eq!(ADAPTER.failed_only_argv(&argv, &failed), None, "{args}");
    }
}

fn listed_names(lines: &str, failed: u64) -> Option<Vec<String>> {
    let stdout = format!(
        "0% tests passed, {failed} tests failed out of {failed}\n\n\
         The following tests FAILED:\n{lines}Errors while running CTest\n"
    );
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: "",
        exit_code: Some(8),
    })
}

/// ctest 4.2.3 prints a test's labels after the reason, at a fixed column.
#[test]
fn labels_after_the_reason_are_not_part_of_the_name() {
    let lines = "\t  2 - fail lbl (Failed)                                 db slow\n\
                 \t  3 - parse (v2) (Failed)\n\
                 \t  4 - tail (x) (Failed)                                 net (tcp)\n\
                 \t  8 - crash (SEGFAULT)                                  q\n\
                 \t  9 - missing (Not Run)                                 q\n\
                 \t  7 - exactly (at the column) abcdefghijklmnop (Failed) zz\n";
    let expected = [
        "fail lbl",
        "parse (v2)",
        "tail (x)",
        "crash",
        "missing",
        "exactly (at the column) abcdefghijklmnop",
    ];
    assert_eq!(
        listed_names(lines, 6),
        Some(expected.map(str::to_string).to_vec())
    );
}

/// A line that reads two ways names nothing: a long name pushes the labels to
/// one space after the reason, and a name may hold a run of spaces.
#[test]
fn an_ambiguous_entry_line_names_none() {
    for line in [
        "\t  5 - a very long test name that goes past the label column by a wide margin indeed (Failed) db (x)\n",
        "\t  6 - dbl (a)  inside (Failed)\n",
    ] {
        assert_eq!(listed_names(line, 1), None, "{line}");
    }
}
