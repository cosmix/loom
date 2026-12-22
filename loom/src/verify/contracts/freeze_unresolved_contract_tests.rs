//! Contracts for D2: a vitest red that fails only because a bare package does
//! not resolve from the run directory is refused at freeze, naming the
//! package and the directory; a red from a relative import of code the stage
//! has yet to write stays an accepted red.

use std::time::Duration;

use crate::testrun::registry;
use crate::verify::contracts::freeze::judge_prepared_result_at;
use crate::verify::contracts::test_support::contract;
use crate::verify::criteria::CriterionResult;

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
fn an_unresolved_bare_package_is_refused() {
    let adapter = registry::by_name("vitest");
    assert!(adapter.is_some(), "the vitest adapter is registered");
    let run = run(
        " FAIL  src/a.test.ts [ src/a.test.ts ]\n",
        "Error [ERR_MODULE_NOT_FOUND]: Cannot find package 'zod' imported from /w/src/a.test.ts\n",
        Some(1),
    );

    let judged = judge_prepared_result_at(&contract(), adapter, &run, Some("web"), ignore, true);

    let message = match judged.judged {
        Ok(report) => panic!(
            "a red caused by an unresolved package froze as outcome `{}`",
            report.outcome
        ),
        Err(message) => message,
    };
    assert!(message.contains("zod"), "{message}");
    assert!(message.contains("web"), "{message}");
}

#[test]
fn an_unresolved_relative_import_stays_an_accepted_red() {
    let adapter = registry::by_name("vitest");
    assert!(adapter.is_some(), "the vitest adapter is registered");
    let run = run(
        " FAIL  src/a.test.ts [ src/a.test.ts ]\n",
        "Error: Failed to resolve import \"./rooms\" from \"src/a.test.ts\". Does the file exist?\n",
        Some(1),
    );

    let judged = judge_prepared_result_at(&contract(), adapter, &run, Some("web"), ignore, true);

    if let Err(message) = &judged.judged {
        panic!("a red from a relative import of unwritten code was refused: {message}");
    }
}
