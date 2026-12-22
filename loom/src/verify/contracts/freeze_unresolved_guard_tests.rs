//! The limits of the unresolved-package refusal: a run in which a test ran, and
//! a runner that is not a JavaScript one, are judged as before.

use std::time::Duration;

use crate::testrun::registry;
use crate::verify::contracts::freeze::judge_prepared_result_at;
use crate::verify::contracts::test_support::contract;
use crate::verify::criteria::CriterionResult;

const UNRESOLVED: &str = "Error: Cannot find package 'zod' imported from /w/src/a.test.ts\n";

fn ignore(_: &str) {}

fn run(stdout: &str, stderr: &str, exit_code: Option<i32>) -> CriterionResult {
    CriterionResult::new(
        "npx vitest run src/a.test.ts".to_string(),
        false,
        stdout.to_string(),
        stderr.to_string(),
        exit_code,
        Duration::ZERO,
        false,
    )
}

#[test]
fn a_failing_test_that_mentions_a_package_is_not_refused() {
    let adapter = registry::by_name("vitest");
    assert!(adapter.is_some(), "the vitest adapter is registered");
    let stdout = format!(" FAIL  src/a.test.ts > t\n{UNRESOLVED}\n Tests  1 failed (1)\n");

    let judged = judge_prepared_result_at(
        &contract(),
        adapter,
        &run(&stdout, "", Some(1)),
        Some("web"),
        ignore,
        true,
    );

    if let Err(message) = &judged.judged {
        panic!("a red from a test that ran was refused: {message}");
    }
}

#[test]
fn the_refusal_tells_a_writer_how_to_import_unwritten_aliased_code() {
    let adapter = registry::by_name("vitest");
    assert!(adapter.is_some(), "the vitest adapter is registered");
    let stderr = "Error: Cannot find package '@app/math.mjs' imported from /w/src/a.test.ts\n";

    let judged = judge_prepared_result_at(
        &contract(),
        adapter,
        &run("", stderr, Some(1)),
        Some("web"),
        ignore,
        true,
    );

    let message = match judged.judged {
        Err(message) => message,
        Ok(report) => panic!("an unresolved alias was accepted: {report:?}"),
    };
    for part in [
        "`@app/math.mjs` in `web`",
        "path alias",
        "has yet to write",
        "import it by a relative path",
    ] {
        assert!(message.contains(part), "missing {part:?}: {message}");
    }
}

#[test]
fn a_rust_adapter_is_never_refused() {
    let adapter = registry::by_name("cargo-test");
    assert!(adapter.is_some(), "the cargo-test adapter is registered");

    let judged = judge_prepared_result_at(
        &contract(),
        adapter,
        &run("", UNRESOLVED, Some(1)),
        Some("web"),
        ignore,
        true,
    );

    if let Err(message) = &judged.judged {
        panic!("a rust run was refused for a JavaScript message: {message}");
    }
}
