use super::*;
use crate::verify::contracts::store::{FreezeRecord, FrozenContract, FREEZE_RECORD_VERSION};
use chrono::Utc;

fn entry(id: &str, file: &str, test: Option<&str>, adapter: Option<&str>) -> FrozenContract {
    FrozenContract {
        id: id.to_string(),
        adapter: adapter.map(str::to_string),
        outcome: "failed".to_string(),
        exit_code: Some(1),
        file: Some(file.to_string()),
        cwd: Some("pkg".to_string()),
        test: test.map(str::to_string),
    }
}

fn record(contracts: Vec<FrozenContract>) -> FreezeRecord {
    FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: "s".to_string(),
        session_id: "session-1".to_string(),
        frozen_at: Utc::now(),
        base: "a".repeat(40),
        files: Vec::new(),
        contracts,
    }
}

fn spec(test: Option<&str>, runner: Option<&str>) -> ContractSpec {
    ContractSpec {
        id: "c".to_string(),
        file: "./tests/c.rs".to_string(),
        test: test.map(str::to_string),
        runner: runner.map(str::to_string),
        cwd: None,
        scenario: "s".to_string(),
        rejects: "r".to_string(),
    }
}

#[test]
fn planner_runner_is_kept_over_the_recorded_adapter() {
    let record = record(vec![entry("c", "tests/c.rs", Some("t"), Some("vitest"))]);
    let kept = effective_contract(&record, &spec(None, Some("cargo")));
    assert_eq!(kept.runner.as_deref(), Some("cargo"));
    let filled = effective_contract(&record, &spec(None, None));
    assert_eq!(filled.runner.as_deref(), Some("vitest"));
}

#[test]
fn recorded_test_beats_a_hint_and_fills_a_missing_test() {
    let record = record(vec![entry("c", "tests/c.rs", Some("recorded"), None)]);
    let beaten = effective_contract(&record, &spec(Some("hint"), None));
    assert_eq!(beaten.test.as_deref(), Some("recorded"));
    let filled = effective_contract(&record, &spec(None, None));
    assert_eq!(filled.test.as_deref(), Some("recorded"));
    let unrecorded = FreezeRecord {
        contracts: vec![entry("c", "tests/c.rs", None, None)],
        ..record
    };
    let hinted = effective_contract(&unrecorded, &spec(Some("hint"), None));
    assert_eq!(hinted.test.as_deref(), Some("hint"));
}

#[test]
fn an_entry_for_another_file_is_not_used() {
    let record = record(vec![entry(
        "c",
        "tests/other.rs",
        Some("recorded"),
        Some("vitest"),
    )]);
    let given = spec(Some("hint"), None);
    assert_eq!(effective_contract(&record, &given), given);
}

#[test]
fn no_entry_returns_the_spec_unchanged() {
    let given = spec(None, None);
    assert_eq!(effective_contract(&record(Vec::new()), &given), given);
}

#[test]
fn recorded_cwd_follows_the_same_entry() {
    let record = record(vec![entry("c", "tests/c.rs", None, None)]);
    assert_eq!(recorded_cwd(&record, &spec(None, None)), Some("pkg"));
}

fn held(id: &str, file: &str) -> (FrozenContract, ContractSpec) {
    let spec = ContractSpec {
        id: id.to_string(),
        file: file.to_string(),
        ..spec(None, None)
    };
    (entry(id, file, None, None), spec)
}

/// Three contracts in `tests/a.rs` and two in `tests/b.rs`.
fn two_files() -> (FreezeRecord, Vec<ContractSpec>) {
    let pairs: Vec<_> = [
        ("a1", "tests/a.rs"),
        ("a2", "tests/a.rs"),
        ("a3", "tests/a.rs"),
        ("b1", "tests/b.rs"),
        ("b2", "tests/b.rs"),
    ]
    .iter()
    .map(|(id, file)| held(id, file))
    .collect();
    let (entries, specs) = pairs.into_iter().unzip();
    (record(entries), specs)
}

#[test]
fn a_file_holds_exactly_its_own_contracts_in_order() {
    let (record, specs) = two_files();
    assert_eq!(
        contracts_held_by(Some(&record), &specs, &["tests/b.rs"]),
        ["b1", "b2"]
    );
    assert_eq!(
        contracts_held_by(Some(&record), &specs, &["tests/a.rs"]),
        ["a1", "a2", "a3"]
    );
}

#[test]
fn both_files_hold_all_five_contracts_once() {
    let (record, specs) = two_files();
    let all = contracts_held_by(
        Some(&record),
        &specs,
        &["tests/b.rs", "tests/a.rs", "tests/a.rs"],
    );
    assert_eq!(all, ["a1", "a2", "a3", "b1", "b2"]);
}

#[test]
fn the_refusal_lists_only_the_contracts_not_named() {
    let (record, specs) = two_files();
    let named = vec!["a2".to_string()];
    let refusal = undisputed_refusal(&record, &specs, &named, "tests/a.rs").unwrap();
    assert_eq!(
        refusal,
        "the replacement for 'tests/a.rs' changes contracts this filing does not dispute: \
         add `--contract a1 --contract a3`"
    );
    let all: Vec<String> = ["a1", "a2", "a3"].map(String::from).to_vec();
    assert_eq!(
        undisputed_refusal(&record, &specs, &all, "tests/a.rs"),
        None
    );
}

#[test]
fn the_trial_line_names_every_held_contract_and_is_absent_when_none() {
    let line = filing_line(&["a1".to_string(), "a3".to_string()]).unwrap();
    assert!(line.contains("ONE dispute"), "{line}");
    assert!(line.ends_with("--contract a1 --contract a3"), "{line}");
    assert_eq!(filing_line(&[]), None);
}

#[test]
fn expansion_adds_every_contract_the_replaced_file_holds() {
    let pairs = [
        held("a1", "tests/a.rs"),
        held("a2", "tests/a.rs"),
        held("b1", "tests/b.rs"),
    ];
    let record = record(pairs.iter().map(|p| p.0.clone()).collect());
    let specs: Vec<_> = pairs.iter().map(|p| p.1.clone()).collect();
    assert_eq!(
        expand_contract_ids(Some(&record), &specs, &["a2".into()], &["tests/a.rs"]),
        ["a2", "a1"]
    );
}

#[test]
fn expansion_without_files_is_the_named_list() {
    assert_eq!(
        expand_contract_ids(None, &[], &["z".into(), "z".into()], &[]),
        ["z", "z"]
    );
}

#[test]
fn expansion_keeps_a_named_id_the_stage_no_longer_lists() {
    let (entry, spec) = held("a", "tests/a.rs");
    assert_eq!(
        expand_contract_ids(
            Some(&record(vec![entry])),
            &[spec],
            &["gone".into()],
            &["tests/a.rs"]
        ),
        ["gone", "a"]
    );
}
