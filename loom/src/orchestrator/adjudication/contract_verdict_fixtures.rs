//! Contract disputes and their `contract-rulings` verdicts, as the apply
//! tests write them.

use std::path::PathBuf;

use chrono::Utc;
use tempfile::TempDir;

use super::tests::{make_stage, write_stage};
use crate::fs::work_dir::WorkDir;
use crate::models::dispute::{
    Citation, ContractRuling, ContractRulingKind, DisputeKind, DisputeVerdict, FileReplacement,
    PlanPatch,
};

use crate::models::stage::Stage;
use crate::utils::sha256_hex;
use crate::verify::contracts::store::{
    self as contract_store, FreezeRecord, FrozenContract, FrozenFile,
};
use crate::verify::contracts::test_support::{
    contract, contract_worktree, red_reports, CONTRACT_CONTENT, CONTRACT_FILE,
};

/// A contract dispute over `ids` carrying `replacements`.
pub(super) fn contract_kind(ids: &[&str], replacements: Vec<FileReplacement>) -> DisputeKind {
    DisputeKind::Contract {
        contract_ids: ids.iter().map(|id| (*id).to_string()).collect(),
        replacements,
    }
}

/// A grounded ruling of `kind` on `contract`.
pub(super) fn ruling(contract: &str, kind: ContractRulingKind) -> ContractRuling {
    ContractRuling {
        contract: contract.to_string(),
        ruling: kind,
        reasoning: format!("judged {contract} on the cited lines"),
        citations: vec![Citation {
            file: "tests/x_contract.rs".to_string(),
            line: Some(1),
            excerpt: "fn rejects_x()".to_string(),
            claim: "the contract's spec decides it".to_string(),
        }],
    }
}

/// A `contract-rulings` verdict of `rulings` carrying `plan_patch` (`{}` for
/// none).
pub(super) fn rulings_verdict(
    rulings: &[(&str, ContractRulingKind)],
    plan_patch: serde_json::Value,
) -> DisputeVerdict {
    DisputeVerdict::ContractRulings {
        rulings: rulings
            .iter()
            .map(|(contract, kind)| ruling(contract, *kind))
            .collect(),
        plan_patch: PlanPatch { inner: plan_patch },
    }
}

/// A repository whose stage worktree holds the contract file, a state
/// directory beside it, and the stage under adjudication with its contract
/// frozen at `CONTRACT_CONTENT`.
pub(super) fn frozen_contract_fixture() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    let worktree = contract_worktree(&repo, "s1");
    let workspace = WorkDir::new(&repo).unwrap();
    workspace.adopt_existing().unwrap();
    let work = workspace.root().to_path_buf();
    let stage = Stage {
        plan_version: 2,
        worktree: Some("s1".to_string()),
        contracts: vec![contract()],
        ..make_stage("s1")
    };
    write_stage(&work, &stage);
    let record = FreezeRecord {
        version: contract_store::FREEZE_RECORD_VERSION,
        stage_id: "s1".to_string(),
        session_id: "contract-session".to_string(),
        frozen_at: Utc::now(),
        base: "main".to_string(),
        files: vec![FrozenFile {
            path: CONTRACT_FILE.to_string(),
            sha256: sha256_hex(CONTRACT_CONTENT),
        }],
        contracts: red_reports().iter().map(FrozenContract::from).collect(),
    };
    let copies = [(CONTRACT_FILE.to_string(), CONTRACT_CONTENT.to_vec())];
    contract_store::write_freeze(&work, &record, &copies).unwrap();
    (tmp, work, worktree)
}
