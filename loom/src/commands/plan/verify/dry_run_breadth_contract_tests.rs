//! Contracts for the dry-run breadth check: a standard stage's acceptance run
//! that executes at least half of the whole suite, as the integration-verify
//! stage's full run of the same runner in the same directory counts it, is
//! reported; nothing is compared across runners or directories, and a run
//! without a count is never reported.

use std::path::PathBuf;

use super::dry_run_breadth::{broad_runs, TestRun, BROAD_SHARE_PERCENT, MIN_SUITE_TESTS};
use crate::models::stage::StageType;

fn run(
    stage_id: &str,
    stage_type: StageType,
    index: usize,
    adapter: &'static str,
    dir: &str,
    full: bool,
    executed: Option<u64>,
) -> TestRun {
    TestRun {
        stage_id: stage_id.to_string(),
        stage_type,
        index,
        adapter,
        dir: PathBuf::from(dir),
        full,
        executed,
    }
}

fn suite(adapter: &'static str, dir: &str, full: bool, executed: u64) -> TestRun {
    run(
        "iv",
        StageType::IntegrationVerify,
        0,
        adapter,
        dir,
        full,
        Some(executed),
    )
}

fn standard(stage_id: &str, adapter: &'static str, dir: &str, executed: Option<u64>) -> TestRun {
    run(
        stage_id,
        StageType::Standard,
        0,
        adapter,
        dir,
        false,
        executed,
    )
}

#[test]
fn breadth_warns_at_half_suite() {
    assert_eq!(BROAD_SHARE_PERCENT, 50);
    assert_eq!(MIN_SUITE_TESTS, 200);
    let runs = [
        suite("vitest", "web", true, 1000),
        run(
            "a",
            StageType::Standard,
            2,
            "vitest",
            "web",
            false,
            Some(500),
        ),
        standard("b", "vitest", "web", Some(499)),
    ];
    let warnings = broad_runs(&runs);
    assert_eq!(
        warnings,
        vec![
            "dry run: stage `a` acceptance #3 ran 500 of the 1000 tests of the whole suite \
             (vitest); narrow it to the stage's own code, the whole suite runs in \
             integration-verify"
                .to_string()
        ],
        "half the suite warns, one-based; 499 of 1000 does not"
    );
    let small = [
        suite("vitest", "web", true, 199),
        run(
            "a",
            StageType::Standard,
            2,
            "vitest",
            "web",
            false,
            Some(150),
        ),
    ];
    let warnings = broad_runs(&small);
    assert!(
        warnings.is_empty(),
        "a suite under 200 tests warns about nothing: {warnings:?}"
    );
}

#[test]
fn breadth_compares_same_runner_and_dir() {
    let runs = [
        suite("cargo-test", "loom", true, 1000),
        standard("other-runner", "vitest", "loom", Some(900)),
        standard("other-dir", "cargo-test", "other", Some(900)),
        suite("cargo-test", "loom", false, 5000),
        standard("same", "cargo-test", "loom", Some(600)),
    ];
    let warnings = broad_runs(&runs);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("stage `same`") && warnings[0].contains("ran 600 of the 1000 tests"),
        "the one warning is the same-runner, same-directory run against the full suite: \
         {warnings:?}"
    );
}

#[test]
fn breadth_ignores_unknown_counts() {
    let unknown = [
        suite("cargo-test", "loom", true, 1000),
        standard("a", "cargo-test", "loom", None),
    ];
    let warnings = broad_runs(&unknown);
    assert!(warnings.is_empty(), "a run without a count: {warnings:?}");
    let no_suite = [standard("a", "cargo-test", "loom", Some(900))];
    let warnings = broad_runs(&no_suite);
    assert!(
        warnings.is_empty(),
        "no integration-verify run: {warnings:?}"
    );
    let alone = [suite("cargo-test", "loom", true, 1000)];
    let warnings = broad_runs(&alone);
    assert!(
        warnings.is_empty(),
        "the integration-verify run alone: {warnings:?}"
    );
}
