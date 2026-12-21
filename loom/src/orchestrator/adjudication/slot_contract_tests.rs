//! Contracts for the adjudicator slot of a contract dispute: only a
//! replacement that keeps every assertion of the filed freeze goes to the
//! assertion-edit slot, and the briefing agrees with the slot.

use std::path::{Path, PathBuf};

use chrono::Utc;
use tempfile::TempDir;

use super::prompt;
use super::slot::slot_for;
use crate::models::dispute::{AdjudicationSlot, DisputeKind, DisputeRequest, FileReplacement};
use crate::models::stage::Stage;
use crate::utils::sha256_hex;
use crate::verify::contracts::store::{self, FreezeRecord, FrozenFile};
use crate::verify::contracts::test_support::{contract, CONTRACT_ID};

const FROZEN: &str = "#[test]\nfn t() { assert_eq!(1 + 1, 2); }\n";
const KEPT: &str = "#[test]\nfn t() {\n    let x = 1;\n    assert_eq!(1 + 1, 2);\n}\n";
const CHANGED: &str = "#[test]\nfn t() {\n    let x = 1;\n    assert!(true);\n}\n";
const RUST_FILE: &str = "tests/x_contract.rs";

/// A canonical work directory holding the freeze of stage `demo`.
struct Fixture {
    _tmp: TempDir,
    work_dir: PathBuf,
}

fn frozen_fixture(file: &str) -> Fixture {
    let tmp = TempDir::new().unwrap();
    let work_dir = tmp.path().canonicalize().unwrap().join(".loom/work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let record = FreezeRecord {
        version: store::FREEZE_RECORD_VERSION,
        stage_id: "demo".to_string(),
        session_id: "contract-session".to_string(),
        frozen_at: Utc::now(),
        base: "main".to_string(),
        files: vec![FrozenFile {
            path: file.to_string(),
            sha256: sha256_hex(FROZEN.as_bytes()),
        }],
        contracts: Vec::new(),
    };
    let copies = vec![(file.to_string(), FROZEN.as_bytes().to_vec())];
    store::write_freeze(&work_dir, &record, &copies).unwrap();
    Fixture {
        _tmp: tmp,
        work_dir,
    }
}

fn dispute(file: &str, content: &str, base_sha256: Option<String>) -> DisputeRequest {
    DisputeRequest {
        id: 4,
        stage_id: "demo".to_string(),
        kind: DisputeKind::Contract {
            contract_ids: vec![CONTRACT_ID.to_string()],
            replacements: vec![FileReplacement {
                file: file.to_string(),
                content: content.to_string(),
                base_sha256,
            }],
        },
        reason: "the setup needs a fixture".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 0,
        created_at: Utc::now(),
    }
}

fn frozen_sha() -> Option<String> {
    Some(sha256_hex(FROZEN.as_bytes()))
}

fn general(request: &DisputeRequest) -> AdjudicationSlot {
    request.kind.adjudication_slot()
}

#[test]
fn fast_slot_needs_every_assertion_kept() {
    let fx = frozen_fixture(RUST_FILE);

    let kept = dispute(RUST_FILE, KEPT, frozen_sha());
    assert_eq!(
        slot_for(&fx.work_dir, &kept),
        AdjudicationSlot::AssertionEdit
    );

    let changed = dispute(RUST_FILE, CHANGED, frozen_sha());
    let slot = slot_for(&fx.work_dir, &changed);
    assert_ne!(slot, AdjudicationSlot::AssertionEdit);
    assert_eq!(slot, general(&changed));
}

#[test]
fn fast_slot_needs_a_profile_and_the_filed_freeze() {
    let txt = frozen_fixture("tests/x_contract.txt");
    let no_profile = dispute("tests/x_contract.txt", KEPT, frozen_sha());
    assert_eq!(slot_for(&txt.work_dir, &no_profile), general(&no_profile));

    let fx = frozen_fixture(RUST_FILE);
    let unset = dispute(RUST_FILE, KEPT, None);
    assert_eq!(slot_for(&fx.work_dir, &unset), general(&unset));

    let other = dispute(RUST_FILE, KEPT, Some(sha256_hex(b"another freeze")));
    assert_eq!(slot_for(&fx.work_dir, &other), general(&other));
}

fn briefing(fx: &Fixture, request: &DisputeRequest) -> String {
    let stage = Stage {
        id: "demo".to_string(),
        contracts: vec![contract()],
        ..Stage::default()
    };
    let plan = Path::new("doc/plans/PLAN-demo.md");
    prompt::build(plan, &stage, request, &fx.work_dir).instructions
}

#[test]
fn fast_slot_and_briefing_agree() {
    const QUESTION: &str = "## The question";
    const STEP_ONE: &str = "## Step 1 — Run and compare the contracts";
    let fx = frozen_fixture(RUST_FILE);

    let kept = dispute(RUST_FILE, KEPT, frozen_sha());
    let instructions = briefing(&fx, &kept);
    assert_eq!(
        slot_for(&fx.work_dir, &kept),
        AdjudicationSlot::AssertionEdit
    );
    assert!(instructions.contains(QUESTION), "{instructions}");
    assert!(!instructions.contains(STEP_ONE), "{instructions}");

    let changed = dispute(RUST_FILE, CHANGED, frozen_sha());
    let instructions = briefing(&fx, &changed);
    assert_ne!(
        slot_for(&fx.work_dir, &changed),
        AdjudicationSlot::AssertionEdit
    );
    assert!(instructions.contains(STEP_ONE), "{instructions}");
    assert!(!instructions.contains(QUESTION), "{instructions}");
}
