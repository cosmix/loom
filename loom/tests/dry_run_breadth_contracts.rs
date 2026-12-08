//! Contract for the dry-run breadth check end to end: a standard stage whose
//! acceptance run executes at least half of the whole suite, as the
//! integration-verify stage's full run counts it, adds one warning to the
//! report `loom plan verify --dry-run` returns. A recording executor stands in
//! for the confined runner.

#[path = "criteria_authoring_contracts/plans.rs"]
mod plans;
#[path = "criteria_authoring_contracts/support.rs"]
mod support;

use loom::commands::plan::verify::dry_run::{run_dry_run_with, DryCommand};
use loom::plan_check::report::VerifyReport;
use plans::v2_plan;
use support::{all_warnings, committed_plan, exited_stdout};

const STANDARD: &str = "cargo test --lib x";
const SUITE: &str = "cargo test --all-targets";
const BREADTH: &str = "of the 1000 tests of the whole suite";

/// A committed version 2 plan whose standard stage `a` runs `STANDARD` and
/// whose integration-verify stage runs `SUITE`, both in working_dir `.`.
fn breadth_plan() -> String {
    let plan = v2_plan("", "")
        .replace("cargo test --test greeting", STANDARD)
        .replace("add-greeting", "a");
    assert!(plan.contains(STANDARD) && plan.contains(SUITE), "{plan}");
    plan
}

/// Dry-runs the plan with the standard stage executing `standard_tests` of
/// which one fails, and the integration-verify stage passing all 1000.
fn dry_run(standard_tests: u64) -> VerifyReport {
    let (_repo, path, mut report) = committed_plan(&breadth_plan());
    let standard_stdout = format!(
        "running {standard_tests} tests\n\ntest result: FAILED. {} passed; 1 failed; 0 ignored; \
         0 measured; 0 filtered out\n",
        standard_tests - 1
    );
    let suite_stdout = "running 1000 tests\n\ntest result: ok. 1000 passed; 0 failed; 0 ignored; \
                        0 measured; 0 filtered out\n";
    run_dry_run_with(&path, &mut report, &mut |command: &DryCommand| {
        let result = match command.command.as_str() {
            STANDARD => exited_stdout(STANDARD, 101, &standard_stdout),
            SUITE => exited_stdout(SUITE, 0, suite_stdout),
            other => exited_stdout(other, 0, ""),
        };
        Ok((result, Vec::new()))
    })
    .expect("the dry run completes");
    report
}

#[test]
fn breadth_reaches_report() {
    let report = dry_run(600);
    let warnings = all_warnings(&report);
    let broad: Vec<&String> = warnings.iter().filter(|w| w.contains(BREADTH)).collect();
    assert_eq!(
        broad.len(),
        1,
        "one breadth warning for stage a: {warnings:?}"
    );
    assert!(
        broad[0].contains("stage `a`") && broad[0].contains("600"),
        "the warning names the stage and its count: {broad:?}"
    );

    let report = dry_run(400);
    let warnings = all_warnings(&report);
    assert!(
        warnings.iter().all(|w| !w.contains(BREADTH)),
        "400 of 1000 is under half the suite: {warnings:?}"
    );
}
