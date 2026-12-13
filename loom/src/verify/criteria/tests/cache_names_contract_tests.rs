//! Contracts `cache-record-keeps-names-within-the-size-cap` and
//! `a-record-written-before-the-names-is-not-a-hit`: a certified pass keeps
//! the passed test names its adapter read, bounded by a byte budget so the
//! record always fits the store cap, and a record of the version before names
//! existed is never served as a hit.

use std::path::Path;
use std::time::Duration;

use tempfile::TempDir;

use crate::models::stage::{AcceptanceCriterion, CommandConfinement};
use crate::verify::criteria::cache::{cache_file_path, compute_cache_key, lookup_pass, store_pass};
use crate::verify::criteria::cache_contract::{
    bounded_names, CriterionContract, CACHE_RECORD_VERSION, MAX_PASSED_NAMES_BYTES,
};
use crate::verify::criteria::cache_fingerprint::InputFingerprint;
use crate::verify::criteria::confine::CommandSpec;
use crate::verify::criteria::criterion_eval::{evaluate, CriterionCommand};
use crate::verify::criteria::result::CriterionResult;
use crate::verify::criteria::zero_tests::passed_names;

const COMMAND: &str = "cargo test --lib";

/// The record version written before cached passes kept test names.
const VERSION_BEFORE_NAMES: u32 = 5;

/// `count` distinct libtest names of exactly `width` bytes each.
fn names(count: usize, width: usize) -> Vec<String> {
    let digits = width - "a::".len();
    (0..count).map(|i| format!("a::{i:0>digits$}")).collect()
}

/// A cargo-test run of `names`, every one passing.
fn passing_run(names: &[String]) -> CriterionResult {
    let count = names.len();
    let mut stdout = format!("running {count} tests\n");
    for name in names {
        stdout.push_str(&format!("test {name} ... ok\n"));
    }
    stdout.push_str(&format!(
        "\ntest result: ok. {count} passed; 0 failed; 0 ignored; 0 measured; \
         0 filtered out; finished in 0.01s\n"
    ));
    CriterionResult::new(
        COMMAND.to_string(),
        true,
        stdout,
        String::new(),
        Some(0),
        Duration::from_millis(5),
        false,
    )
}

fn criterion() -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(COMMAND.to_string())
}

/// A criterion running `COMMAND` under the zero-test guard.
fn guarded_contract() -> CriterionContract {
    CriterionContract::new(
        &CommandSpec::shell(COMMAND),
        &criterion(),
        Duration::from_secs(60),
        CommandConfinement::Confined,
    )
    .with_zero_test_guard(true)
}

fn fingerprint() -> InputFingerprint {
    InputFingerprint {
        digest: "input-digest".to_string(),
    }
}

/// Evaluate `result` as the runner does and store the pass in `work_dir`;
/// whether `store_pass` stored it.
fn evaluate_and_store(work_dir: &Path, cwd: &Path, result: &CriterionResult) -> bool {
    let contract = guarded_contract();
    let command = CriterionCommand {
        written: COMMAND,
        expanded: COMMAND,
        cwd,
    };
    let (verdict, failures) = evaluate(&criterion(), &contract, result, &command);
    assert!(failures.is_empty(), "the run passes: {failures:?}");
    store_pass(
        work_dir,
        &contract,
        &fingerprint(),
        result,
        result.duration,
        verdict,
    )
    .expect("store_pass")
}

/// The passed names of the pass `work_dir` serves for the guarded contract.
fn reloaded_names(work_dir: &Path) -> Option<Vec<String>> {
    let record = lookup_pass(work_dir, &guarded_contract(), &fingerprint())
        .expect("the stored pass is a hit");
    record.verdict.passed_tests
}

#[test]
fn cache_record_keeps_names_within_the_size_cap() {
    let cwd = TempDir::new().expect("cwd");

    let hundred = names(100, 40);
    let run = passing_run(&hundred);
    assert_eq!(
        passed_names(COMMAND, cwd.path(), &run),
        Some(hundred.clone())
    );
    let work_dir = TempDir::new().expect("work dir");
    assert!(evaluate_and_store(work_dir.path(), cwd.path(), &run));
    assert_eq!(reloaded_names(work_dir.path()), Some(hundred));

    let many = names(4200, 40);
    let run = passing_run(&many);
    assert_eq!(passed_names(COMMAND, cwd.path(), &run), None);
    let work_dir = TempDir::new().expect("work dir");
    assert!(
        evaluate_and_store(work_dir.path(), cwd.path(), &run),
        "a pass whose names exceed the budget is still stored"
    );
    assert_eq!(reloaded_names(work_dir.path()), None);

    // The budget is bytes, not a name count: 4,000 names of 40 bytes are
    // under a 4,096-name cap yet about 160 KiB, past the 32 KiB record cap.
    assert_eq!(bounded_names(names(4000, 40)), None);
    let per_name = 40 + 12;
    let fits = MAX_PASSED_NAMES_BYTES / per_name;
    assert_eq!(bounded_names(names(fits, 40)), Some(names(fits, 40)));
    assert_eq!(bounded_names(names(fits + 1, 40)), None);

    // The largest list the budget admits still fits the record cap.
    let widest = names(fits, 40);
    let work_dir = TempDir::new().expect("work dir");
    assert!(evaluate_and_store(
        work_dir.path(),
        cwd.path(),
        &passing_run(&widest)
    ));
    assert_eq!(reloaded_names(work_dir.path()), Some(widest));
}

#[test]
fn a_record_written_before_the_names_is_not_a_hit() {
    let cwd = TempDir::new().expect("cwd");
    let work_dir = TempDir::new().expect("work dir");
    let run = passing_run(&names(2, 40));
    assert!(evaluate_and_store(work_dir.path(), cwd.path(), &run));
    assert!(lookup_pass(work_dir.path(), &guarded_contract(), &fingerprint()).is_some());

    let key = compute_cache_key(&guarded_contract(), &fingerprint()).expect("cache key");
    let path = cache_file_path(work_dir.path(), &key);
    let text = std::fs::read_to_string(&path).expect("read record");
    let mut record: serde_json::Value = serde_json::from_str(&text).expect("parse record");
    assert_eq!(record["version"], serde_json::json!(CACHE_RECORD_VERSION));
    record["version"] = serde_json::json!(VERSION_BEFORE_NAMES);
    let rewritten = serde_json::to_string_pretty(&record).expect("serialize record");
    std::fs::write(&path, rewritten).expect("rewrite record");

    assert!(
        lookup_pass(work_dir.path(), &guarded_contract(), &fingerprint()).is_none(),
        "a record of version {VERSION_BEFORE_NAMES} predates the names and must not be a hit"
    );
}
