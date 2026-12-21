use super::*;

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
