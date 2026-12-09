use super::*;
use crate::testrun::fixture_support::words;

fn out(stdout: &str) -> RunOutput<'_> {
    RunOutput {
        stdout,
        stderr: "",
        exit_code: Some(0),
    }
}

const TWO_BINARIES: &str = "\
running 6 tests
test a::passes ... ok
test a::slow ... ignored
test a::slower ... ignored, takes minutes
test a::breaks ... FAILED
test a::panics - should panic ... ok
test a::panics_with - should panic with message ... ok

test result: FAILED. 2 passed; 1 failed; 2 ignored; 0 measured; 0 filtered out

running 2 tests
test b::passes ... ok
test b::second ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
";

#[test]
fn passed_tests_reads_ok_lines_of_every_binary() {
    let passed = passed_tests(&out(TWO_BINARIES));
    let expected = [
        "a::passes",
        "a::panics",
        "a::panics_with",
        "b::passes",
        "b::second",
    ];
    assert_eq!(passed, Some(expected.map(str::to_string).to_vec()));
}

#[test]
fn passed_tests_is_none_without_a_running_line() {
    assert_eq!(passed_tests(&out("")), None);
    let build_error = RunOutput {
        stdout: "",
        stderr: "error[E0425]: cannot find value `x`\n",
        exit_code: Some(101),
    };
    assert_eq!(passed_tests(&build_error), None);
}

#[test]
fn passed_tests_is_empty_when_every_test_is_ignored() {
    let all_ignored = "running 2 tests\ntest a ... ignored\ntest b ... ignored, why\n";
    assert_eq!(passed_tests(&out(all_ignored)), Some(Vec::new()));
}

#[test]
fn selection_equivalent_accepts_the_gates_own_shapes() {
    for command in [
        "cargo test --lib",
        "cargo test --lib a::b",
        "cargo test --lib -- --exact a::x b::y",
        "cargo test --lib --locked",
        "cargo test --manifest-path loom/Cargo.toml --lib -- --exact a --test-threads=1",
        "cargo test --lib --no-fail-fast -q -- --nocapture --skip slow --test-threads 2",
    ] {
        assert!(selection_equivalent(&words(command)), "{command}");
    }
}

#[test]
fn selection_equivalent_rejects_anything_the_gate_command_lacks() {
    for command in [
        "cargo test",
        "cargo test a::b",
        "cargo test -- --exact a::x",
        "cargo test --tests",
        "cargo test --all-targets",
        "cargo test --bins",
        "cargo test --bin tool",
        "cargo test --bin=tool --locked",
        "cargo test --test e2e",
        "cargo test --test it -- --exact a::x",
        "cargo test --lib --test e2e",
        "cargo test --lib --doc",
        "cargo test --lib --examples",
        "cargo test --lib --benches",
        "cargo test --manifest-path loom/Cargo.toml --test e2e",
        "cargo test --features x",
        "cargo test --features=x",
        "cargo test --all-features",
        "cargo test --no-default-features",
        "cargo test --release",
        "cargo test --profile dev",
        "cargo test -p core",
        "cargo test --workspace",
        "cargo test --doc",
        "cargo test --frobnicate",
        "cargo test -- --ignored",
        "cargo test -- --include-ignored",
        "cargo test -- --frobnicate",
        "cargo test -- -- x",
        "RUN_E2E=1 cargo test",
        "env CI=1 cargo test",
        "cargo +nightly test",
        "cargo build",
        "cargo test --test",
        "cargo test --manifest-path",
        "cargo test -- --test-threads many",
        "cargo test -- --skip",
        "sh -c 'cargo test'",
    ] {
        assert!(!selection_equivalent(&words(command)), "{command}");
    }
    assert!(!selection_equivalent(&[]));
}

/// The cases above lack `--lib` and fail on that alone; each of these has it
/// and fails on its own option or environment.
#[test]
fn selection_equivalent_rejects_a_lib_command_with_an_option_the_gate_lacks() {
    assert!(selection_equivalent(&words("cargo test --lib")));
    for command in [
        "cargo test --lib --features slow",
        "cargo test --lib -- --ignored",
        "cargo test --lib -- --include-ignored",
        "RUN_E2E=1 cargo test --lib",
        "env CI=1 cargo test --lib",
    ] {
        assert!(!selection_equivalent(&words(command)), "{command}");
    }
}
