use super::*;
use crate::utils::sha256_hex;
use chrono::Utc;

const FROZEN: &str = "#[test]\nfn rejects_x() { assert!(rejects(\"x\")); }\n";
const KEPT: &str = "#[test]\nfn rejects_x() { let setup = 1; assert!(rejects(\"x\")); }\n";

fn fixture(file: &str, content: &str, hash: Option<String>) -> (tempfile::TempDir, DisputeRequest) {
    let tmp = tempfile::tempdir().unwrap();
    let record = FreezeRecord {
        version: store::FREEZE_RECORD_VERSION,
        stage_id: "demo".into(),
        session_id: "session".into(),
        frozen_at: Utc::now(),
        base: "main".into(),
        files: vec![store::FrozenFile {
            path: file.into(),
            sha256: sha256_hex(FROZEN.as_bytes()),
        }],
        contracts: Vec::new(),
    };
    store::write_freeze(
        tmp.path(),
        &record,
        &[(file.into(), FROZEN.as_bytes().to_vec())],
    )
    .unwrap();
    let request = DisputeRequest {
        id: 1,
        stage_id: "demo".into(),
        kind: DisputeKind::Contract {
            contract_ids: vec!["rejects-x".into()],
            replacements: vec![FileReplacement {
                file: file.into(),
                content: content.into(),
                base_sha256: hash,
            }],
        },
        reason: "setup".into(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 0,
        created_at: Utc::now(),
    };
    (tmp, request)
}

fn hash() -> Option<String> {
    Some(sha256_hex(FROZEN.as_bytes()))
}

#[test]
fn a_replacement_keeping_every_assertion_takes_the_edit_slot() {
    let (tmp, request) = fixture("tests/x_contract.rs", KEPT, hash());
    assert_eq!(
        slot_for(tmp.path(), &request),
        AdjudicationSlot::AssertionEdit
    );
}

#[test]
fn a_changed_assertion_keeps_the_general_slot() {
    let (tmp, request) = fixture(
        "tests/x_contract.rs",
        "#[test]\nfn rejects_x() { assert!(true); }\n",
        hash(),
    );
    assert_eq!(slot_for(tmp.path(), &request), AdjudicationSlot::General);
}

#[test]
fn a_file_without_a_language_profile_keeps_the_general_slot() {
    let (tmp, request) = fixture("tests/x_contract.txt", KEPT, hash());
    assert_eq!(slot_for(tmp.path(), &request), AdjudicationSlot::General);
}

#[test]
fn a_replacement_filed_against_another_freeze_keeps_the_general_slot() {
    for digest in [None, Some(sha256_hex(b"other"))] {
        let (tmp, request) = fixture("tests/x_contract.rs", KEPT, digest);
        assert_eq!(slot_for(tmp.path(), &request), AdjudicationSlot::General);
    }
}

#[test]
fn a_contract_dispute_without_replacements_keeps_the_general_slot() {
    let (tmp, mut request) = fixture("tests/x_contract.rs", KEPT, hash());
    if let DisputeKind::Contract { replacements, .. } = &mut request.kind {
        replacements.clear();
    }
    assert_eq!(slot_for(tmp.path(), &request), AdjudicationSlot::General);
}

#[test]
fn an_integrity_dispute_keeps_its_own_slot() {
    use crate::models::dispute::IntegritySnapshot;
    use crate::models::integrity::EventKind;
    let (tmp, mut request) = fixture("tests/x_contract.rs", KEPT, hash());
    request.kind = DisputeKind::Integrity {
        event_ids: vec!["edit".into()],
        evidence: vec![IntegritySnapshot {
            id: "edit".into(),
            kind: EventKind::AssertionEdit,
            language: None,
            path: None,
            base: None,
            current: None,
            current_sha256: None,
            detail: Vec::new(),
        }],
    };
    assert_eq!(
        slot_for(tmp.path(), &request),
        request.kind.adjudication_slot()
    );
    assert_eq!(
        slot_for(tmp.path(), &request),
        AdjudicationSlot::AssertionEdit
    );
}
