use std::fs;

use super::fixture_support::{load, words};
use super::rerun::{narrowed_command, sole_runner_invocation};
use super::{recognize, registry, RunOutput};

fn narrow(runner: &str, command: &str, failed: &[&str]) -> Option<Vec<String>> {
    let failed: Vec<_> = failed.iter().map(|name| (*name).to_owned()).collect();
    registry::by_name(runner)
        .unwrap()
        .failed_only_argv(&words(command), &failed)
}

fn fixture_names(runner: &str) -> Vec<String> {
    let (stdout, stderr, exit_code) = load(runner, "one-fail");
    registry::by_name(runner)
        .unwrap()
        .failed_tests(&RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code,
        })
        .unwrap()
}

#[test]
fn pytest_keeps_its_arguments_and_names_the_node_ids() {
    let first = "tests/test_a.py::test_x";
    let second = "tests/test_b.py::test_y[1-2]";
    assert_eq!(
        narrow(
            "pytest",
            "uv run pytest tests/ -q -k fast",
            &[first, second]
        )
        .unwrap(),
        ["uv", "run", "pytest", "-q", "-k", "fast", first, second]
    );
    assert_eq!(
        narrow("pytest", "python3 -m pytest tests", &[first]).unwrap(),
        ["python3", "-m", "pytest", first]
    );
    assert!(narrow("pytest", "pytest tests", &["-x"]).is_none());
    assert!(narrow("pytest", "pytest tests", &[]).is_none());
    assert!(narrow("pytest", "pytest -- tests", &[first]).is_none());

    let failed = fixture_names("pytest");
    assert_eq!(failed, ["test_fixture.py::test_beta_fails"]);
    let adapter = registry::by_name("pytest").unwrap();
    let argv = words("python3 -m pytest test_fixture.py -q");
    assert_eq!(
        adapter.failed_only_argv(&argv, &failed).unwrap(),
        [
            "python3",
            "-m",
            "pytest",
            "-q",
            "test_fixture.py::test_beta_fails"
        ]
    );
}

#[test]
fn go_test_adds_a_run_pattern() {
    assert_eq!(
        narrow(
            "go-test",
            "go test ./... -count=1",
            &["TestBetaFails", "TestOther"]
        )
        .unwrap(),
        words("go test ./... -count=1 -run ^(TestBetaFails|TestOther)$")
    );
    for command in [
        "go test -run ^TestAlpha$ ./pkg",
        "go test -run=^TestAlpha$ ./pkg",
        "go test -test.run ^TestAlpha$ ./pkg",
        "go test -test.run=^TestAlpha$ ./pkg",
    ] {
        assert_eq!(
            narrow("go-test", command, &["TestBetaFails"]).unwrap(),
            ["go", "test", "./pkg", "-run", "^(TestBetaFails)$"]
        );
    }
    for (names, pattern) in [
        (
            &["TestX/sub_a", "TestX/sub_b"][..],
            "^(TestX)$/^(sub_a|sub_b)$",
        ),
        (&["TestX", "TestX/sub_a"], "^(TestX)$"),
        (&["TestA/s1", "TestB/s2"], "^(TestA|TestB)$"),
        (&["TestX/a.b"], r"^(TestX)$/^(a\.b)$"),
    ] {
        assert_eq!(
            narrow("go-test", "go test", names).unwrap(),
            ["go", "test", "-run", pattern]
        );
    }
    assert_eq!(fixture_names("go-test"), ["TestBetaFails"]);
}

#[test]
fn go_test_declines_fuzz_list_and_bench_modes() {
    for flag in [
        "-fuzz",
        "-list",
        "-bench",
        "-test.fuzz",
        "-test.list",
        "-test.bench",
    ] {
        assert!(narrow("go-test", &format!("go test {flag}=."), &["TestBetaFails"]).is_none());
    }
}

#[test]
fn jest_and_vitest_add_a_title_pattern() {
    assert_eq!(
        narrow(
            "jest",
            "bunx jest fixture.test.js",
            &["beta_fails", "suite › inner test"]
        )
        .unwrap(),
        [
            "bunx",
            "jest",
            "fixture.test.js",
            "-t",
            "^(?:beta_fails|suite inner test)$"
        ]
    );
    for command in ["jest -t x", "jest --testNamePattern=x"] {
        assert!(narrow("jest", command, &["beta_fails"]).is_none());
    }
    assert_eq!(
        narrow(
            "vitest",
            "bunx vitest run fixture.test.js",
            &[
                "fixture.test.js > beta_fails",
                "fixture.test.js > outer > inner"
            ]
        )
        .unwrap(),
        [
            "bunx",
            "vitest",
            "run",
            "fixture.test.js",
            "-t",
            "^beta_fails$|^outer(?: > | )inner$"
        ]
    );
    assert!(narrow("vitest", "vitest run", &["beta_fails"]).is_none());
    assert!(narrow("vitest", "vitest watch", &["fixture.test.js > beta_fails"]).is_none());
}

#[test]
fn cargo_test_appends_exact_names() {
    assert_eq!(
        narrow(
            "cargo-test",
            "cargo test --lib parse -- --nocapture",
            &["tests::beta_fails", "a::b::c"]
        )
        .unwrap(),
        [
            "cargo",
            "test",
            "--lib",
            "--",
            "--nocapture",
            "--exact",
            "tests::beta_fails",
            "a::b::c"
        ]
    );
    assert_eq!(
        narrow("cargo-test", "cargo test", &["n"]).unwrap(),
        ["cargo", "test", "--", "--exact", "n"]
    );
    assert_eq!(
        narrow(
            "cargo-test",
            "cargo test -p foo --test api -- --exact old",
            &["n"]
        )
        .unwrap(),
        ["cargo", "test", "-p", "foo", "--test", "api", "--", "--exact", "n"]
    );
    assert_eq!(
        narrow("cargo-test", "cargo +nightly test", &["n"]).unwrap(),
        ["cargo", "+nightly", "test", "--", "--exact", "n"]
    );
    assert!(narrow("cargo-test", "cargo test", &["-x"]).is_none());
}

#[test]
fn nextest_strips_the_binary_id() {
    assert_eq!(
        narrow(
            "cargo-nextest",
            "cargo nextest run --lib",
            &["fixture tests::beta_fails", "fixture tests::gamma"]
        )
        .unwrap(),
        [
            "cargo",
            "nextest",
            "run",
            "--lib",
            "-E",
            "test(=tests::beta_fails) or test(=tests::gamma)"
        ]
    );
    assert_eq!(
        narrow(
            "cargo-nextest",
            "cargo nextest r beta",
            &["fixture tests::beta_fails"]
        )
        .unwrap(),
        ["cargo", "nextest", "r", "-E", "test(=tests::beta_fails)"]
    );
    assert!(narrow(
        "cargo-nextest",
        "cargo nextest run -E all()",
        &["fixture a"]
    )
    .is_none());
    assert!(narrow("cargo-nextest", "cargo nextest run", &["test_name"]).is_none());
    assert!(narrow("cargo-nextest", "cargo nextest run", &["fixture a(b"]).is_none());
}

#[test]
fn a_script_or_compound_command_is_not_one_invocation() {
    let temp = tempfile::TempDir::new().unwrap();
    let cwd = temp.path();
    fs::write(cwd.join("package.json"), r#"{"scripts":{"test":"jest"}}"#).unwrap();
    for command in [
        "npm test",
        "ruff check . && pytest tests",
        "pytest tests | tee out",
        "cd sub; pytest",
        "pytest tests/*.py",
        "echo hi",
    ] {
        assert!(sole_runner_invocation(command, cwd).is_none(), "{command}");
    }
    for command in ["pytest -q", "FOO=1 pytest -q"] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert_eq!(sole.dir, cwd);
        assert_eq!(sole.argv, words(command));
    }
    let sole = sole_runner_invocation("cd sub && pytest -q", cwd).unwrap();
    assert_eq!(sole.dir, cwd.join("sub"));
    assert_eq!(sole.argv, words("pytest -q"));
}

#[test]
fn a_narrowed_command_keeps_its_directory_and_quotes_its_words() {
    let temp = tempfile::TempDir::new().unwrap();
    let cwd = temp.path();
    let failed = ["a.py::t[1]".to_string()];
    for (command, expected) in [
        ("cd sub && pytest -q", "cd sub && pytest -q 'a.py::t[1]'"),
        ("pytest -q", "pytest -q 'a.py::t[1]'"),
    ] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert_eq!(
            narrowed_command(&sole, cwd, &failed).as_deref(),
            Some(expected)
        );
    }
    let sole = sole_runner_invocation("go test -fuzz FuzzX", cwd).unwrap();
    assert!(narrowed_command(&sole, cwd, &["TestX".into()]).is_none());
    let sole = sole_runner_invocation("cd / && pytest -q", cwd).unwrap();
    assert!(narrowed_command(&sole, cwd, &failed).is_none());
    let sole = sole_runner_invocation("pytest -q -k 'a\nb'", cwd).unwrap();
    assert!(narrowed_command(&sole, cwd, &failed).is_none());
}

#[test]
fn every_adapter_declines_an_empty_name_list() {
    for adapter in registry::all() {
        assert!(
            adapter.failed_only_argv(&["x".into()], &[]).is_none(),
            "{}",
            adapter.name()
        );
    }
}

#[test]
fn args_are_a_suffix_of_argv() {
    for (runner, head, command_words, failed) in [
        (
            "pytest",
            "env FOO=1 uv run pytest",
            &["pytest"][..],
            "test_x.py::test_y",
        ),
        (
            "go-test",
            "env FOO=1 /usr/bin/go test",
            &["go", "test"],
            "TestY",
        ),
        ("jest", "env FOO=1 bunx jest", &["jest"], "test_y"),
        (
            "vitest",
            "env FOO=1 bunx vitest",
            &["vitest"],
            "test_x.js > test_y",
        ),
        (
            "cargo-test",
            "env FOO=1 cargo +nightly test",
            &["cargo", "test"],
            "test_y",
        ),
        (
            "cargo-nextest",
            "env FOO=1 cargo +nightly nextest run",
            &["cargo", "nextest", "run"],
            "test_x test_y",
        ),
    ] {
        let command = format!("{head} operand");
        let argv = words(&command);
        let args = recognize::command_args(&argv, command_words).unwrap();
        assert_eq!(args, ["operand"]);
        assert_eq!(argv[..argv.len() - args.len()], words(head));
        assert!(narrow(runner, &command, &[failed])
            .unwrap()
            .starts_with(&words(head)));
        for invalid in ["bad\nname", "bad\0name"] {
            assert!(narrow(runner, &command, &[invalid]).is_none(), "{runner}");
        }
    }
}

#[test]
fn a_run_that_stops_at_the_first_failure_is_not_narrowed() {
    let temp = tempfile::TempDir::new().unwrap();
    let cwd = temp.path();
    let failed = ["a.py::t".to_string()];
    for command in [
        "pytest -x",
        "pytest --exitfirst",
        "pytest --maxfail=2",
        "pytest --maxfail 2",
    ] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert!(narrowed_command(&sole, cwd, &failed).is_none(), "{command}");
    }
    let go = ["TestX".to_string()];
    for command in ["go test ./... -failfast", "go test --failfast ./..."] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert!(narrowed_command(&sole, cwd, &go).is_none(), "{command}");
    }
    let named = ["fixture a.test.js x".to_string()];
    for command in ["jest --bail", "jest --bail=2"] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert!(narrowed_command(&sole, cwd, &named).is_none(), "{command}");
    }
    let sole = sole_runner_invocation("pytest -q", cwd).unwrap();
    assert!(narrowed_command(&sole, cwd, &failed).is_some());
}

#[test]
fn an_early_stop_is_read_in_short_and_in_environment_words() {
    let temp = tempfile::TempDir::new().unwrap();
    let cwd = temp.path();
    for (command, name) in [
        ("jest -b", "a"),
        ("go test -v -test.failfast", "TestX"),
        ("GOFLAGS=-failfast go test -v ./...", "TestX"),
        ("GOFLAGS='-mod=mod -failfast' go test -v ./...", "TestX"),
        ("PYTEST_ADDOPTS=--maxfail=1 pytest", "a.py::t"),
        (
            "GOFLAGS='-failfast -buildvcs=false' go test -v ./...",
            "TestX",
        ),
    ] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert!(
            narrowed_command(&sole, cwd, &[name.to_string()]).is_none(),
            "{command}"
        );
    }
    for (command, name) in [
        ("go test -v -failfast=false", "TestX"),
        ("pytest -b", "a.py::t"),
    ] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert!(
            narrowed_command(&sole, cwd, &[name.to_string()]).is_some(),
            "{command}"
        );
    }
}

#[test]
fn nextest_is_narrowed_only_when_the_run_did_not_fail_fast() {
    let temp = tempfile::TempDir::new().unwrap();
    let cwd = temp.path();
    let failed = ["fixture tests::beta_fails".to_string()];
    for command in ["cargo nextest run", "cargo nextest run --fail-fast"] {
        let sole = sole_runner_invocation(command, cwd).unwrap();
        assert!(narrowed_command(&sole, cwd, &failed).is_none(), "{command}");
    }
    let sole = sole_runner_invocation("cargo nextest run --no-fail-fast", cwd).unwrap();
    assert!(narrowed_command(&sole, cwd, &failed).is_some());
}

#[test]
fn a_jest_suite_load_failure_is_not_a_test_name() {
    for runner in ["jest", "vitest"] {
        let command = format!("bunx {runner} fixture.test.js");
        assert!(
            narrow(runner, &command, &["Test suite failed to run"]).is_none(),
            "{runner}"
        );
    }
}
