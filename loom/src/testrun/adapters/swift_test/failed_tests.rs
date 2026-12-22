use regex::Regex;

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
    let single = &["ModuleTests.FooTests.testFails"][..];
    let multiple = &[
        "ModuleTests.BarTests.testWrong",
        "ModuleTests.FooTests.testFails",
        "ModuleTests.FooTests.testThrows",
    ][..];
    for (scenario, expected) in [
        ("one-fail", single),
        ("suite", single),
        ("failed/two-failures", multiple),
    ] {
        let names = fixture_names("swift-test", scenario);
        assert_eq!(
            names,
            Some(expected.iter().map(|name| name.to_string()).collect()),
            "{scenario}"
        );
    }

    let (stdout, _, exit_code) = load("swift-test", "failed/two-failures");
    let first = "Test Case 'ModuleTests.BarTests.testWrong' failed (0.001 seconds).";
    let last = "Test Case 'ModuleTests.FooTests.testThrows' failed (0.001 seconds).";
    let names = ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout
            .replace(first, &format!("\x1b[31m{first}\x1b[0m"))
            .replace(last, ""),
        stderr: &format!("{first}\n{last}"),
        exit_code,
    });
    assert_eq!(
        names,
        Some(multiple.iter().map(|name| name.to_string()).collect())
    );
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in ["one-pass", "no-match", "build-error", "killed/plain"] {
        assert_eq!(fixture_names("swift-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_swift_testing_failure_names_none() {
    for scenario in [
        "failed/xctest-and-swift-testing",
        "failed/swift-testing-only",
    ] {
        assert_eq!(fixture_names("swift-test", scenario), None, "{scenario}");
    }

    let (stdout, _, exit_code) = load("swift-test", "one-fail");
    for stderr in [
        "✘ Test addsUp() recorded an issue",
        "Test run with 1 test in 1 suite failed after 0.001 seconds with 1 issue.",
        "Test run with 2 tests failed after 0.001 seconds with 1 issue.",
    ] {
        assert_eq!(
            ADAPTER.failed_tests(&RunOutput {
                stdout: &stdout,
                stderr,
                exit_code
            }),
            None,
            "{stderr}"
        );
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
        "mix-test",
        "ctest",
    ] {
        assert_eq!(fixture_names(adapter, "one-fail"), None, "{adapter}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    assert_eq!(fixture_names("swift-test", "failed/multi-assertion"), None);

    let (stdout, stderr, exit_code) = load("swift-test", "failed/two-failures");
    let stdout = stdout.replace(
        "Test Case 'ModuleTests.FooTests.testThrows' failed (0.001 seconds).\n",
        "",
    );
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code
        }),
        None
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    for (command, names, expected) in [
        (
            "swift test",
            "ModuleTests.FooTests.testFails ModuleTests.BarTests.testWrong",
            r"swift test --filter ^(ModuleTests\.FooTests/testFails|ModuleTests\.BarTests/testWrong)$",
        ),
        (
            "swift test --parallel --filter FooTests --skip Slow",
            "M.C.t",
            r"swift test --parallel --skip Slow --filter ^(M\.C/t)$",
        ),
        (
            "env CI=1 swift test",
            "C.m",
            r"env CI=1 swift test --filter ^(([^/]*\.)?C/m)$",
        ),
        (
            "swift test --filter=FooTests --configuration release --filter Other --skip-build",
            "M.C.t",
            r"swift test --configuration release --skip-build --filter ^(M\.C/t)$",
        ),
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &words(names)),
            Some(words(expected)),
            "{command}"
        );
    }
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let argv = words("swift test");
    for (class, method, other) in [
        ("M.C+", "t", "M.CC/t"),
        ("M.C", "t(1)", "M.C/t1"),
        ("M.C", "a|b", "M.C/a"),
        ("M.C", "x[1]", "M.C/x1"),
    ] {
        let expected = format!("^({}/{})$", regex_literal(class), regex_literal(method));
        let selection = ADAPTER.failed_only_argv(&argv, &[format!("{class}.{method}")]);
        assert_eq!(
            selection,
            Some(vec![
                "swift".into(),
                "test".into(),
                "--filter".into(),
                expected.clone()
            ])
        );
        let filter = Regex::new(&expected).unwrap();
        assert!(filter.is_match(&format!("{class}/{method}")));
        assert!(!filter.is_match(other));
        assert!(!filter.is_match(&format!("{class}/{method}Suffix")));
    }
}

#[test]
fn a_selection_it_cannot_make_gives_none() {
    let argv = words("swift test");
    assert_eq!(ADAPTER.failed_only_argv(&argv, &[]), None);
    for name in ["M.C.t\n", "M.C.t\0", "NoDot", ".t", "C.", "M.C/t.m"] {
        assert_eq!(
            ADAPTER.failed_only_argv(&argv, &[name.to_owned()]),
            None,
            "{name:?}"
        );
    }
    assert_eq!(
        ADAPTER.failed_only_argv(&words("swift build"), &words("M.C.t")),
        None
    );
}

fn names_in(stdout: &str, stderr: &str) -> Option<Vec<String>> {
    ADAPTER.failed_tests(&RunOutput {
        stdout,
        stderr,
        exit_code: Some(1),
    })
}

/// `BarTests` finishes and prints its total; the process then dies in
/// `FooTests`.
#[test]
fn a_crash_after_a_finished_class_names_none() {
    let (stdout, _, _) = load("swift-test", "failed/two-failures");
    let last_kept = "Test Case 'ModuleTests.FooTests.testBar' passed (0.001 seconds).\n";
    let end = stdout.find(last_kept).expect("testBar line") + last_kept.len();
    let cut = &stdout[..end];
    assert_eq!(names_in(cut, "Fatal error: boom\n"), None);
    assert_eq!(names_in(cut, ""), None, "open suites alone");
    let open_case = format!("{cut}Test Case 'ModuleTests.FooTests.testFails' started.\n");
    assert_eq!(names_in(&open_case, ""), None, "open case");
}

/// `--parallel` runs each test in its own process: one fails, another crashes
/// and its buffered lines are lost.
#[test]
fn a_crashed_parallel_process_names_none() {
    let (stdout, _, _) = load("swift-test", "one-fail");
    assert!(names_in(&stdout, "").is_some());
    for crash in [
        "error: Exited with signal code 4",
        "error: Exited with unexpected signal code 11",
        "Tests/FooTests.swift:4: Fatal error: boom",
    ] {
        assert_eq!(names_in(&stdout, crash), None, "{crash}");
    }
}
