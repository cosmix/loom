//! Which output lets each runner's failed names stand for the whole run.

use super::fixture_support::words;
use super::{registry, RunOutput};

/// Whether `runner`, run as `command`, takes `names` for every failure the
/// `output` shows.
fn accounts(runner: &str, command: &str, output: &str, names: &[&str]) -> bool {
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    let out = RunOutput {
        stdout: output,
        stderr: "",
        exit_code: Some(1),
    };
    registry::by_name(runner)
        .expect("registered adapter")
        .names_every_failure(&words(command), &out, &names)
}

fn libtest(binaries: usize, rerun_hint: &str) -> String {
    let mut output = "running 1 test\ntest t ... FAILED\n\
        test result: FAILED. 0 passed; 1 failed; 0 ignored;\n"
        .repeat(binaries);
    output.push_str(&format!(
        "error: test failed, to rerun pass `{rerun_hint}`\n"
    ));
    output
}

#[test]
fn cargo_test_needs_every_target_run_or_exactly_one() {
    let output = libtest(1, "--lib");
    for command in [
        "cargo test --lib",
        "cargo test --doc",
        "cargo test --test it",
        "cargo test --bin=tool -p one",
        "cargo test --package one --example demo",
        "cargo test --no-fail-fast",
        "cargo test --workspace --no-fail-fast",
    ] {
        assert!(
            accounts("cargo-test", command, &output, &["t"]),
            "{command}"
        );
    }
    for command in [
        "cargo test",
        "cargo test name",
        "cargo test --lib --test it",
        "cargo test --tests",
        "cargo test --all-targets",
        "cargo test --lib --workspace",
        "cargo test --lib -p one -p two",
        "cargo test -- --lib",
    ] {
        assert!(
            !accounts("cargo-test", command, &output, &["t"]),
            "{command}"
        );
    }
    let member = libtest(1, "-p one --lib");
    assert!(!accounts("cargo-test", "cargo test --lib", &member, &["t"]));
    assert!(accounts(
        "cargo-test",
        "cargo test -p one --lib",
        &member,
        &["t"]
    ));
}

#[test]
fn cargo_test_rejects_a_binary_that_reported_no_result() {
    let command = "cargo test --no-fail-fast";
    let crashed = format!(
        "{}running 2 tests\nerror: test failed, to rerun pass `--test it`\n",
        libtest(1, "--lib")
    );
    assert!(!accounts("cargo-test", command, &crashed, &["t"]));
    let no_harness = format!(
        "{}error: test failed, to rerun pass `--test plain`\n",
        libtest(1, "--lib")
    );
    assert!(!accounts("cargo-test", command, &no_harness, &["t"]));
    // One name, failing in two binaries.
    let twice = libtest(2, "--lib");
    assert!(!accounts("cargo-test", command, &twice, &["t"]));
}

#[test]
fn go_counts_top_level_names_and_wants_every_failed_package_named() {
    let subtest = "--- FAIL: TestA (0.00s)\n    --- FAIL: TestA/one (0.00s)\nFAIL\nFAIL\ta\t0.1s\n";
    let names = ["TestA", "TestA/one"];
    assert!(accounts("go-test", "go test ./...", subtest, &names));
    let after_a_pass = format!("ok  \ta\t0.1s\n{subtest}");
    assert!(accounts("go-test", "go test ./...", &after_a_pass, &names));
    for unnamed in [
        "--- FAIL: TestA (0.00s)\nFAIL\ta\t0.1s\nexit status 2\nFAIL\tb\t0.1s\n",
        "--- FAIL: TestA (0.00s)\npanic: boom\n\nFAIL\ta\t0.1s\n",
        "--- FAIL: TestA (0.00s)\nFAIL\ta\t0.1s\nFAIL\tb [build failed]\n",
    ] {
        assert!(!accounts("go-test", "go test ./...", unnamed, &["TestA"]));
    }
}

#[test]
fn pytest_counts_errors_beside_failures_and_refuses_an_early_stop() {
    let both = "1 failed, 1 error in 0.01s\n";
    assert!(accounts("pytest", "pytest", both, &["a::x", "a::y"]));
    assert!(!accounts("pytest", "pytest", both, &["a::x"]));
    let stopped = "!!!!!!!! stopping after 1 failures !!!!!!!!\n1 failed in 0.01s\n";
    assert!(!accounts("pytest", "pytest", stopped, &["a::x"]));
    assert!(!accounts("pytest", "pytest", "no summary\n", &[]));
}

#[test]
fn a_suite_that_did_not_load_leaves_a_failure_unnamed() {
    let jest = "  ● Test suite failed to run\nTests:       1 failed, 1 total\n";
    assert!(!accounts(
        "jest",
        "jest",
        jest,
        &["Test suite failed to run"]
    ));
    let vitest = " Failed Suites 1 \n      Tests  1 failed (1)\n";
    assert!(!accounts("vitest", "vitest run", vitest, &["a > x"]));
    let unhandled = " Unhandled Errors \n      Tests  1 failed (1)\n";
    assert!(!accounts("vitest", "vitest run", unhandled, &["a > x"]));
    let plain = " Test Files  1 failed (1)\n      Tests  1 failed (1)\n";
    assert!(accounts("vitest", "vitest run", plain, &["a > x"]));
}

#[test]
fn nextest_counts_timed_out_tests_with_the_failed_ones() {
    let summary = "     Summary [   0.012s] 3 tests run: 1 passed, 1 failed, 1 timed out\n";
    let command = "cargo nextest run --no-fail-fast";
    assert!(accounts("cargo-nextest", command, summary, &["b a", "b c"]));
    assert!(!accounts("cargo-nextest", command, summary, &["b a"]));
}

#[test]
fn a_runner_without_a_failed_count_never_narrows() {
    assert!(!accounts("cargo-test", "cargo test --lib", "", &["t"]));
    assert!(!accounts("unittest", "python -m unittest", "", &["t"]));
}

/// Each output is what `go test` 1.25 printed for the described package.
#[test]
fn go_wants_every_started_test_ended_and_the_closing_fail_line() {
    let verbose = "=== RUN   TestA\n--- FAIL: TestA (0.00s)\n";
    let fatal = "=== RUN   TestB\n2026/01/02 10:00:00 x\nFAIL\ta\t0.01s\nFAIL\n";
    let open_line = "=== RUN   TestB\nx--- FAIL: TestB (0.00s)\nFAIL\nFAIL\ta\t0.01s\nFAIL\n";
    let both_open = "x=== RUN   TestB\nx--- FAIL: TestB (0.00s)\nFAIL\nFAIL\ta\t0.01s\nFAIL\n";
    let quiet_fatal = "--- FAIL: TestA (0.00s)\n2026/01/02 10:00:00 x\nFAIL\ta\t0.01s\nFAIL\n";
    let quiet_open =
        "--- FAIL: TestA (0.00s)\nx--- FAIL: TestB (0.00s)\nFAIL\nFAIL\ta\t0.01s\nFAIL\n";
    let never_ended = "=== RUN   TestB\nFAIL\nFAIL\ta\t0.01s\nFAIL\n";
    for output in [
        format!("{verbose}{fatal}"),
        format!("{verbose}{open_line}"),
        format!("{verbose}{both_open}"),
        format!("{verbose}{never_ended}"),
        quiet_fatal.to_string(),
        quiet_open.to_string(),
        format!("{verbose}FAIL\nFAIL\ta\t0.01s\n=== RUN   TestB\n"),
        format!("{verbose}FAIL\n"),
    ] {
        assert!(
            !accounts("go-test", "go test -v ./...", &output, &["TestA"]),
            "{output}"
        );
    }
}

/// Recorded from `go test` 1.25: a parallel test with a subtest beside a
/// failed one, a skipped test, coverage, a repeated test (`-count=2`), a
/// package without tests and a passed one.
#[test]
fn go_reads_parallel_subtests_coverage_and_several_packages() {
    let output = "=== RUN   TestC\n=== PAUSE TestC\n=== RUN   TestD\n=== PAUSE TestD\n\
        === CONT  TestC\n=== RUN   TestC/s\n=== PAUSE TestC/s\n=== CONT  TestD\n\
        === RUN   TestD/s_x\n--- FAIL: TestD (0.00s)\n    --- FAIL: TestD/s_x (0.00s)\n\
        === CONT  TestC/s\n--- PASS: TestC (0.00s)\n    --- PASS: TestC/s (0.00s)\n\
        === RUN   TestS\n    b_test.go:4: no\n--- SKIP: TestS (0.00s)\n\
        FAIL\ncoverage: 100.0% of statements\nFAIL\tex/b\t0.004s\n\
        \tex/d\t\tcoverage: 0.0% of statements\n?   \tex/e\t[no test files]\n\
        === RUN   TestA\n--- PASS: TestA (0.00s)\n=== RUN   TestA\n--- PASS: TestA (0.00s)\n\
        PASS\nok  \tex/f\t0.002s\nFAIL\n";
    let command = "go test -v -cover ./...";
    assert!(accounts(
        "go-test",
        command,
        output,
        &["TestD", "TestD/s_x"]
    ));
}

/// Jest 30 with `bail: 1` in its config: the counts it printed for three
/// files of which it ran one.
#[test]
fn jest_wants_every_suite_run() {
    let tests = "Tests:       1 failed, 1 total\nRan all test suites.\n";
    for (suites, complete) in [
        ("Test Suites: 1 failed, 1 of 3 total\n", false),
        ("Test Suites: 1 failed, 1 skipped, 1 of 2 total\n", false),
        ("", false),
        ("Test Suites: 1 failed, 1 total\n", true),
        ("Test Suites: 1 failed, 2 passed, 3 total\n", true),
    ] {
        let output = format!("  ● a1\n{suites}{tests}");
        assert_eq!(
            accounts("jest", "jest", &output, &["a1"]),
            complete,
            "{suites}"
        );
    }
}

/// Vitest 5 with `bail: 1` in its config, in turn: files never started, the
/// rest of a file never started, and a parallel file whose tests it marked
/// skipped.
#[test]
fn vitest_wants_every_file_and_test_run() {
    for (files, tests, complete) in [
        ("1 failed (4)", "1 failed | 1 passed (2)", false),
        ("1 failed (1)", "1 failed (3)", false),
        ("1 failed | 1 passed (2)", "1 failed | 2 skipped (3)", false),
        ("1 failed", "1 failed", false),
        ("1 failed | 1 passed (2)", "1 failed | 2 passed (3)", true),
        (
            "1 failed (1)",
            "1 failed | 1 passed | 1 expected fail | 1 todo (4)",
            true,
        ),
    ] {
        let output = format!(" Test Files  {files}\n      Tests  {tests}\n");
        assert_eq!(
            accounts("vitest", "vitest run", &output, &["a > x"]),
            complete,
            "{output}"
        );
    }
}

/// pytest 9: `-x` from `addopts` on a narrow terminal and `pytest.exit` with
/// two lines. A plugin (pytest-dependency) or an incremental-tests hook skips
/// or xfails a test because another one failed.
#[test]
fn pytest_refuses_a_stop_it_names_and_a_test_it_did_not_run() {
    for output in [
        "! stopping after 1 failures !\n1 failed in 0.01s\n",
        "!!!!! _pytest.outcomes.Exit: line one\nline two !!!!!\n1 failed in 0.13s\n",
        "1 failed, 1 skipped in 0.01s\n",
        "1 failed, 1 passed, 1 xfailed in 0.01s\n",
    ] {
        assert!(!accounts("pytest", "pytest", output, &["a::x"]), "{output}");
    }
    let finished = "1 failed, 2 passed, 3 deselected, 1 warning in 0.01s\n";
    assert!(accounts("pytest", "pytest", finished, &["a::x"]));
    let interrupted = RunOutput {
        stdout: finished,
        stderr: "",
        exit_code: Some(2),
    };
    let adapter = registry::by_name("pytest").expect("registered adapter");
    assert!(!adapter.names_every_failure(&words("pytest"), &interrupted, &["a::x".to_string()]));
}

/// Written from nextest's documented summary: `N/M tests run` after a cancel.
#[test]
fn nextest_wants_every_test_of_its_summary_run_and_counted() {
    let command = "cargo nextest run --no-fail-fast";
    for (counts, complete) in [
        ("2/5 tests run: 1 passed, 1 failed, 0 skipped", false),
        ("3 tests run: 1 passed, 1 failed, 0 skipped", false),
        ("3 tests run: 2 passed (1 flaky), 1 failed, 4 skipped", true),
    ] {
        let output = format!("     Summary [   0.012s] {counts}\n");
        assert_eq!(
            accounts("cargo-nextest", command, &output, &["b a"]),
            complete,
            "{counts}"
        );
    }
}

/// libtest's unstable `--fail-fast` prints a result for the tests it reached.
#[test]
fn cargo_test_wants_every_started_test_counted() {
    let output = "running 3 tests\ntest t ... FAILED\n\
        test result: FAILED. 1 passed; 1 failed; 0 ignored;\n";
    assert!(!accounts("cargo-test", "cargo test --lib", output, &["t"]));
}

#[test]
fn go_counts_a_subtest_with_its_top_level_test() {
    let names = ["TestA", "TestA/one", "TestB/two"].map(str::to_string);
    let go = registry::by_name("go-test").expect("registered adapter");
    assert_eq!(go.counted_tests(&names), 2);
    let pytest = registry::by_name("pytest").expect("registered adapter");
    assert_eq!(pytest.counted_tests(&names), 3);
}

#[test]
fn pytest_reads_an_id_with_a_space_inside_its_parameter() {
    let stdout = "FAILED t.py::test_p[hello world]\n\
        FAILED t.py::test_p[a - b] - AssertionError: [1] - [2]\n\
        ERROR could not connect to the service\n";
    let out = RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(1),
    };
    let adapter = registry::by_name("pytest").expect("registered adapter");
    assert_eq!(
        adapter.failed_tests(&out),
        Some(vec![
            "t.py::test_p[hello world]".to_string(),
            "t.py::test_p[a - b]".to_string()
        ])
    );
}

#[test]
fn pytest_never_passes_an_argument_file_as_a_test_name() {
    let adapter = registry::by_name("pytest").expect("registered adapter");
    let argv = words("pytest -q");
    assert!(adapter
        .failed_only_argv(&argv, &["@args.txt".to_string()])
        .is_none());
}
