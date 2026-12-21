//! Pins `expand_contract_ids`: a contract dispute that replaces a file names every current contract that file holds.

use crate::plan::schema::ContractSpec;
use crate::verify::contracts::store::{
    expand_contract_ids, FreezeRecord, FrozenContract, FrozenFile, FREEZE_RECORD_VERSION,
};
use chrono::Utc;

fn entry(id: &str, file: &str) -> FrozenContract {
    FrozenContract {
        id: id.to_string(),
        adapter: Some("cargo-test".to_string()),
        outcome: "failed".to_string(),
        exit_code: Some(1),
        file: Some(file.to_string()),
        cwd: None,
        test: None,
    }
}

fn spec(id: &str, file: &str) -> ContractSpec {
    ContractSpec {
        id: id.to_string(),
        file: file.to_string(),
        test: None,
        runner: None,
        cwd: None,
        scenario: "s".to_string(),
        rejects: "r".to_string(),
    }
}

fn frozen(path: &str) -> FrozenFile {
    FrozenFile {
        path: path.to_string(),
        sha256: "0".repeat(64),
    }
}

/// A freeze holding `tests/a.rs` (a1, a2) and `tests/b.rs` (b1).
fn record() -> FreezeRecord {
    FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: "s".to_string(),
        session_id: "session-1".to_string(),
        frozen_at: Utc::now(),
        base: "a".repeat(40),
        files: vec![frozen("tests/a.rs"), frozen("tests/b.rs")],
        contracts: vec![
            entry("a1", "tests/a.rs"),
            entry("a2", "tests/a.rs"),
            entry("b1", "tests/b.rs"),
        ],
    }
}

fn names(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[test]
fn expand_adds_every_contract_of_a_replaced_file() {
    let record = record();
    let specs = [
        spec("a1", "tests/a.rs"),
        spec("a2", "tests/a.rs"),
        spec("b1", "tests/b.rs"),
    ];
    let expanded = expand_contract_ids(Some(&record), &specs, &names(&["a2"]), &["tests/a.rs"]);
    // The named id first, then the file's other contract; b1 belongs to a file
    // this filing does not replace.
    assert_eq!(expanded, names(&["a2", "a1"]));
}

#[test]
fn expand_skips_a_contract_an_amendment_deleted() {
    let record = record();
    let specs = [spec("a1", "tests/a.rs"), spec("b1", "tests/b.rs")];
    let expanded = expand_contract_ids(Some(&record), &specs, &names(&["a1"]), &["tests/a.rs"]);
    // a2 stays in the freeze record but the stage no longer lists it.
    assert_eq!(expanded, names(&["a1"]));
}
