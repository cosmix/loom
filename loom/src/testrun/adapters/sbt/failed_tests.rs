use crate::testrun::adapters::sbt::ADAPTER;
use crate::testrun::fixture_support::load;
use crate::testrun::{RunOutput, TestRunnerAdapter};

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn load_failed(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn failed_from(stdout: &str, stderr: &str, exit_code: Option<i32>) -> Option<Vec<String>> {
    ADAPTER.failed_tests(&RunOutput {
        stdout,
        stderr,
        exit_code,
    })
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    assert_eq!(
        load_failed("sbt", "failed/one-fail.scalatest"),
        Some(owned(&[
            "example.FailSpec beta fails",
            "example.FailSpec delta fails",
        ]))
    );
    assert_eq!(
        load_failed("sbt", "failed/one-fail.two-suites"),
        Some(owned(&[
            "example.FailSpec beta fails",
            "example.sub.OtherSpec zeta fails",
        ]))
    );
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in ["one-pass", "no-match", "build-error"] {
        assert_eq!(load_failed("sbt", scenario), None, "{scenario}");
    }
    for scenario in ["one-fail", "suite"] {
        let (stdout, stderr, exit_code) = load("sbt", scenario);
        assert!(
            !stdout.contains("Failed tests:"),
            "{scenario} should have no Failed tests: block"
        );
        assert_eq!(failed_from(&stdout, &stderr, exit_code), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    assert_eq!(load_failed("cargo-test", "one-fail"), None);
    assert_eq!(load_failed("maven", "one-fail"), None);
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) = load("sbt", "failed/one-fail.scalatest");

    let higher_count = stdout.replacen("Failed 2", "Failed 3", 1);
    assert_eq!(failed_from(&higher_count, &stderr, exit_code), None);

    let missing_line = stdout.replacen("[info] - delta fails *** FAILED ***\n", "", 1);
    assert_eq!(failed_from(&missing_line, &stderr, exit_code), None);

    let nested = stdout
        .replacen(
            "[info] - delta fails *** FAILED ***\n",
            "[info] - delta fails *** FAILED ***\n[info]   - inner *** FAILED ***\n",
            1,
        )
        .replacen("Failed 2", "Failed 3", 1);
    assert_eq!(failed_from(&nested, &stderr, exit_code), None);
}

#[test]
fn a_passing_suite_beside_the_failed_one_is_ignored() {
    let (stdout, stderr, exit_code) = load("sbt", "failed/one-fail.scalatest");
    let with_passing = stdout.replacen(
        "[info] FailSpec:\n",
        "[info] PassSpec:\n[info] - alpha passes\n[info] FailSpec:\n",
        1,
    );
    assert_eq!(
        failed_from(&with_passing, &stderr, exit_code),
        Some(owned(&[
            "example.FailSpec beta fails",
            "example.FailSpec delta fails",
        ]))
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &owned(&["sbt", "test"]),
            &owned(&[
                "example.FailSpec beta fails",
                "example.FailSpec delta fails",
            ]),
        ),
        Some(owned(&[
            "sbt",
            r#"testOnly example.FailSpec -- -t "beta fails" -t "delta fails""#,
        ]))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &owned(&["sbt", "-Dx=y", "core/test"]),
            &owned(&["example.sub.OtherSpec zeta fails"]),
        ),
        Some(owned(&[
            "sbt",
            "-Dx=y",
            r#"core/testOnly example.sub.OtherSpec -- -t "zeta fails""#,
        ]))
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let sample = owned(&["example.FailSpec beta fails"]);
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "testOnly", "example.FailSpec"]), &sample),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "testOnly example.FailSpec"]), &sample),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &owned(&["sbt", "test"]),
            &owned(&[r#"example.FailSpec say "hi""#]),
        ),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "test"]), &owned(&["example.FailSpec a;b"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "project core", "test"]), &sample),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &owned(&["sbt", "test"]),
            &owned(&["example.FailSpec a.b (x)*"]),
        ),
        Some(owned(&[
            "sbt",
            r#"testOnly example.FailSpec -- -t "a.b (x)*""#,
        ]))
    );
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let sample = owned(&["example.FailSpec beta fails"]);
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "a/test", "b/test"]), &sample),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "test", "it/test"]), &sample),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "test it/test"]), &sample),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "a/test"]), &sample),
        Some(owned(&[
            "sbt",
            r#"a/testOnly example.FailSpec -- -t "beta fails""#,
        ]))
    );
}

#[test]
fn ambiguous_suite_header_and_unsafe_text_give_none() {
    let (stdout, stderr, exit_code) = load("sbt", "failed/one-fail.scalatest");
    let ambiguous = stdout.replacen(
        "[error] \texample.FailSpec\n",
        "[error] \texample.FailSpec\n[error] \tother.FailSpec\n",
        1,
    );
    assert_eq!(failed_from(&ambiguous, &stderr, exit_code), None);

    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "test"]), &[]),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["cargo", "test"]), &owned(&["a.B c"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "test"]), &owned(&[r"example.FailSpec a\b"]),),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&owned(&["sbt", "test"]), &owned(&["example.FailSpec a\nb"]),),
        None
    );
}

/// One project of an aggregate build: a suite with one failed test.
fn project(package: &str, suite: &str) -> String {
    format!(
        "[info] {suite}:\n[info] - breaks *** FAILED ***\n\
         [error] Failed: Total 2, Failed 1, Errors 0, Passed 1\n\
         [error] Failed tests:\n[error] \t{package}.{suite}\n"
    )
}

#[test]
fn an_aggregate_build_counts_the_failures_of_every_total_line() {
    let both = project("one", "FailSpec") + &project("two", "OtherSpec");
    assert_eq!(
        failed_from(&both, "", Some(1)),
        Some(owned(&["one.FailSpec breaks", "two.OtherSpec breaks"]))
    );
    let unnamed = "[error] Failed: Total 2, Failed 1, Errors 0, Passed 1\n";
    let beside = unnamed.to_owned() + &project("two", "OtherSpec");
    assert_eq!(failed_from(&beside, "", Some(1)), None);
}

#[test]
fn an_errored_or_uncompiled_project_beside_the_failed_one_names_none() {
    let (stdout, stderr, exit_code) = load("sbt", "failed/one-fail.scalatest");
    for extra in [
        "[error] Error: Total 1, Failed 0, Errors 1, Passed 0\n",
        "[error] Error during tests:\n[error] \tother.BrokenSpec\n",
        "[error] (other / Test / compileIncremental) Compilation failed\n",
    ] {
        let beside = format!("{extra}{stdout}");
        assert_eq!(failed_from(&beside, &stderr, exit_code), None, "{extra}");
    }
}

#[test]
fn a_failed_class_without_a_recorded_failed_test_names_none() {
    let (stdout, stderr, exit_code) = load("sbt", "failed/one-fail.scalatest");
    let listed = stdout.replacen(
        "[error] \texample.FailSpec\n",
        "[error] \texample.FailSpec\n[error] \texample.BrokenSpec\n",
        1,
    );
    assert_ne!(listed, stdout);
    assert_eq!(failed_from(&listed, &stderr, exit_code), None);
}

/// FlatSpec, FunSpec and WordSpec print the subject on its own line; the line
/// below it is not the test's whole name.
#[test]
fn a_spec_style_with_a_subject_line_names_none() {
    let stdout = "[info] StackSpec:\n[info] A Stack\n[info] - should pop *** FAILED ***\n\
                  [info]   1 did not equal 2 (StackSpec.scala:5)\n\
                  [info] *** 1 TEST FAILED ***\n\
                  [error] Failed: Total 1, Failed 1, Errors 0, Passed 0\n\
                  [error] Failed tests:\n[error] \texample.StackSpec\n";
    assert_eq!(failed_from(stdout, "", Some(1)), None);
    let without_subject = stdout.replace("[info] A Stack\n", "");
    assert_eq!(
        failed_from(&without_subject, "", Some(1)),
        Some(owned(&["example.StackSpec should pop"]))
    );
}
