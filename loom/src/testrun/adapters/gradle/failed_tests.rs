use super::super::ADAPTER;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, TestRunnerAdapter};

fn failed_in(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn narrow(command: &str, failed: &[&str]) -> Option<Vec<String>> {
    let failed: Vec<_> = failed.iter().map(|name| (*name).to_owned()).collect();
    ADAPTER.failed_only_argv(&words(command), &failed)
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let cases: &[(&str, &[&str])] = &[
        (
            "failed/one-fail.multi",
            &[
                "sample.AlphaTest > fails()",
                "sample.AlphaTest > boom()",
                "sample.BetaTest > adds two numbers",
            ],
        ),
        ("failed/one-fail.junit4", &["sample.OldTest > fails"]),
        (
            "failed/one-fail.nested",
            &["sample.OuterTest$InnerTest > inner()"],
        ),
        ("one-fail", &["AlphaTest > fails()"]),
        ("suite", &["AlphaTest > fails()"]),
    ];
    for (scenario, names) in cases {
        assert_eq!(
            failed_in("gradle", scenario).as_deref().unwrap(),
            *names,
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in ["one-pass", "no-match", "build-error"] {
        assert_eq!(failed_in("gradle", scenario), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for adapter in ["cargo-test", "pytest"] {
        assert_eq!(failed_in(adapter, "one-fail"), None, "{adapter}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("gradle", "failed/one-fail.multi");
    for stdout in [
        stdout.replace("3 failed", "4 failed"),
        stdout.replace("sample.AlphaTest > boom() FAILED\n", ""),
    ] {
        let output = RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code,
        };
        assert_eq!(ADAPTER.failed_tests(&output), None);
    }
}

#[test]
fn repeated_events_are_counted_once_in_first_seen_order() {
    let output = RunOutput {
        stdout: concat!(
            "> Task :test FAILED\r\n",
            "\x1b[31ma.Z > fails() FAILED\x1b[0m\r\n",
            "    a.Indented > ignored() FAILED\r\n",
            "a.A > boom() FAILED \t\r\n",
        ),
        stderr: "a.Z > fails() FAILED\n2 tests completed, 2 failed\n",
        exit_code: Some(1),
    };
    assert_eq!(
        ADAPTER.failed_tests(&output).unwrap(),
        ["a.Z > fails()", "a.A > boom()"]
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    for (command, name, expected) in [
        (
            "./gradlew test --continue --info",
            "sample.AlphaTest > fails()",
            "./gradlew test --tests sample.AlphaTest.fails --continue --info",
        ),
        (
            "gradle clean :app:test -p svc",
            "sample.OldTest > fails",
            "gradle clean :app:test --tests sample.OldTest.fails -p svc",
        ),
        (
            "env CI=1 ./gradlew -p test clean :test --info",
            "a.B > m()",
            "env CI=1 ./gradlew -p test clean :test --tests a.B.m --info",
        ),
    ] {
        assert_eq!(narrow(command, &[name]), Some(words(expected)));
    }
}

#[test]
fn two_names_are_not_narrowed_because_a_pass_prints_no_count() {
    let names = ["sample.AlphaTest > fails()", "sample.AlphaTest > boom()"];
    assert_eq!(narrow("./gradlew test --continue --info", &names), None);
    let output = RunOutput {
        stdout: "> Task :test\n\nBUILD SUCCESSFUL in 1s\n",
        stderr: "",
        exit_code: Some(0),
    };
    assert_eq!(ADAPTER.parse(&output).executed, Some(1));
    assert_eq!(ADAPTER.counted_tests(&names.map(str::to_owned)), 2);
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    for (command, name) in [
        ("gradle :test", "sample.BetaTest > adds two numbers"),
        ("gradle :test", "sample.OuterTest$InnerTest > inner()"),
        ("gradle :test integrationTest", "a.B > m()"),
        ("gradle :test :app:test", "a.B > m()"),
        ("gradle :test", "a.B > m*()"),
        ("gradle :test", "a.B > m() > invocation"),
    ] {
        assert_eq!(narrow(command, &[name]), None, "{command}: {name}");
    }
    assert_eq!(
        narrow("gradle :test", &["a.b_1.C2 > m_3()"]),
        Some(words("gradle :test --tests a.b_1.C2.m_3"))
    );
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let names = ["a.B > m()"];
    for command in [
        "gradle test",
        "./gradlew test",
        "./gradlew clean test",
        "gradle clean test -p svc",
        "gradle test --no-continue",
        "gradle test --continue --no-continue",
        "gradle test -p --continue",
    ] {
        assert_eq!(narrow(command, &names), None, "{command}");
    }
    for command in ["gradle :test", "gradle :app:test", "gradle test --continue"] {
        assert!(narrow(command, &names).is_some(), "{command}");
    }
}

#[test]
fn an_existing_selection_is_not_widened() {
    for command in ["gradle :test --tests X", "gradle :test --tests=X"] {
        assert_eq!(narrow(command, &["a.B > m()"]), None, "{command}");
    }
}

#[test]
fn two_spellings_of_one_method_produce_a_single_selector() {
    assert_eq!(
        narrow("gradle :test", &["a.B > m()", "a.B > m"]),
        Some(words("gradle :test --tests a.B.m"))
    );
}

#[test]
fn a_compile_error_beside_a_test_failure_names_none() {
    let (stdout, stderr, exit_code) = load("gradle", "failed/one-fail.multi");
    for error in [
        "> Compilation failed; see the compiler error output for details.",
        "> Compilation error. See log for more details",
        "> Task :billing:compileTestKotlin FAILED",
    ] {
        let beside = format!("{stdout}\n{error}\n");
        let output = RunOutput {
            stdout: &beside,
            stderr: &stderr,
            exit_code,
        };
        assert_eq!(ADAPTER.failed_tests(&output), None, "{error}");
    }
}
