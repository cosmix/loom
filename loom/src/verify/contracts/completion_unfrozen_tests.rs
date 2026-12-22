//! Tests of the unfrozen check.

use chrono::Utc;
use tempfile::TempDir;

use super::*;
use crate::plan::schema::ContractSpec;
use crate::utils::sha256_hex;
use crate::verify::contracts::store::{
    write_freeze, FreezeRecord, FrozenFile, FREEZE_RECORD_VERSION,
};

fn contract(file: &str, test: &str, runner: &str) -> ContractSpec {
    ContractSpec {
        id: "rejects-empty-order".to_string(),
        file: file.to_string(),
        test: Some(test.to_string()),
        runner: Some(runner.to_string()),
        cwd: None,
        scenario: "an empty order arrives".to_string(),
        rejects: "accepting it".to_string(),
    }
}

fn stage_with(stage_type: StageType, contracts: Vec<ContractSpec>) -> Stage {
    Stage {
        id: "orders-stage".to_string(),
        stage_type,
        plan_version: 2,
        contracts,
        ..Stage::default()
    }
}

#[test]
fn a_check_of_an_unfrozen_stage_fails() {
    let fixtures = [
        (
            "tests/test_orders.py",
            "tests/test_orders.py::test_rejects_empty_order",
            "pytest",
        ),
        (
            "tests/orders_contract.rs",
            "rejects_empty_order",
            "cargo-test",
        ),
    ];
    for (file, test, runner) in fixtures {
        let tmp = TempDir::new().unwrap();
        let stage = stage_with(StageType::Standard, vec![contract(file, test, runner)]);

        let check = unfrozen_check(&stage, tmp.path())
            .unwrap()
            .expect("an unfrozen standard stage with contracts fails");
        assert!(!check.passed(), "{check:?}");
        let error = format!("{:#}", check.into_result(&stage.id).unwrap_err());
        assert!(
            error.contains("contracts are not frozen: 1 contract(s) of stage orders-stage"),
            "{file}: {error}"
        );
    }
}

#[test]
fn a_stage_without_contracts_is_unaffected() {
    let tmp = TempDir::new().unwrap();
    let stage = stage_with(StageType::Standard, Vec::new());

    assert_eq!(unfrozen_check(&stage, tmp.path()).unwrap(), None);
}

#[test]
fn a_frozen_stage_is_unaffected() {
    let tmp = TempDir::new().unwrap();
    let file = "tests/orders_contract.rs";
    let body = b"#[test]\nfn rejects_empty_order() { panic!(); }\n";
    let stage = stage_with(
        StageType::Standard,
        vec![contract(file, "rejects_empty_order", "cargo-test")],
    );
    let record = FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: stage.id.clone(),
        session_id: "writer-1".to_string(),
        frozen_at: Utc::now(),
        base: "a".repeat(40),
        files: vec![FrozenFile {
            path: file.to_string(),
            sha256: sha256_hex(body),
        }],
        contracts: Vec::new(),
    };
    write_freeze(tmp.path(), &record, &[(file.to_string(), body.to_vec())]).unwrap();

    assert_eq!(unfrozen_check(&stage, tmp.path()).unwrap(), None);
}

#[test]
fn a_stage_that_is_not_standard_is_unaffected() {
    let tmp = TempDir::new().unwrap();
    let stage = stage_with(
        StageType::IntegrationVerify,
        vec![contract(
            "tests/test_orders.py",
            "tests/test_orders.py::test_rejects_empty_order",
            "pytest",
        )],
    );

    assert_eq!(unfrozen_check(&stage, tmp.path()).unwrap(), None);
}

#[test]
fn the_message_strips_control_characters_from_the_stage_id() {
    let message = unfrozen_message("bad\x1b[31m\n\r\t\0id", 2);

    assert!(!message.chars().any(char::is_control), "{message:?}");
    assert_eq!(
        message,
        "contracts are not frozen: 2 contract(s) of stage bad[31mid wait for the writer's freeze"
    );
}
