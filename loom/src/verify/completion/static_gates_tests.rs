//! The frozen-file gate and the line a completion stops with.

use std::fs;

use chrono::Utc;
use tempfile::TempDir;

use super::{ensure_clean, frozen_files_gate, StaticOutcome, STATIC_GAPS_LINE};
use crate::models::stage::{Stage, StageType};
use crate::plan::schema::ContractSpec;
use crate::utils::sha256_hex;
use crate::verify::contracts::store::{
    write_freeze, FreezeRecord, FrozenFile, FREEZE_RECORD_VERSION,
};

const FILE: &str = "src/frozen_contract_tests.rs";
const ORIGINAL: &str = "fn frozen() { assert_eq!(1, 1); }\n";

/// A worktree holding one frozen file, its freeze record and the stage.
struct Frozen {
    state: TempDir,
    worktree: TempDir,
    stage: Stage,
}

impl Frozen {
    fn new() -> Self {
        let state = TempDir::new().expect("state dir");
        let worktree = TempDir::new().expect("worktree");
        fs::create_dir_all(worktree.path().join("src")).expect("create src");
        fs::write(worktree.path().join(FILE), ORIGINAL).expect("write frozen file");
        let record = FreezeRecord {
            version: FREEZE_RECORD_VERSION,
            stage_id: "s1".to_string(),
            session_id: "session-1".to_string(),
            frozen_at: Utc::now(),
            base: "0".repeat(40),
            files: vec![FrozenFile {
                path: FILE.to_string(),
                sha256: sha256_hex(ORIGINAL.as_bytes()),
            }],
            contracts: Vec::new(),
        };
        let files = [(FILE.to_string(), ORIGINAL.as_bytes().to_vec())];
        write_freeze(state.path(), &record, &files).expect("write freeze");
        let mut stage = Stage::new("s1".into(), None);
        stage.id = "s1".into();
        stage.stage_type = StageType::Standard;
        stage.contracts = vec![ContractSpec {
            id: "frozen".to_string(),
            file: FILE.to_string(),
            test: None,
            runner: None,
            cwd: None,
            scenario: "one frozen file".to_string(),
            rejects: "an edit".to_string(),
        }];
        Self {
            state,
            worktree,
            stage,
        }
    }

    fn gate(&self) -> anyhow::Result<()> {
        let root = self.worktree.path();
        frozen_files_gate(&self.stage, self.state.path(), root, root)
    }
}

#[test]
fn an_untouched_frozen_file_passes() {
    Frozen::new().gate().expect("no drift");
}

#[test]
fn a_changed_frozen_file_is_a_gap() {
    let frozen = Frozen::new();
    fs::write(frozen.worktree.path().join(FILE), "fn frozen() {}\n").expect("edit");

    let error = frozen.gate().expect_err("drift").to_string();

    assert!(error.contains(FILE) && error.contains("changed"), "{error}");
}

#[test]
fn a_missing_frozen_file_is_a_gap() {
    let frozen = Frozen::new();
    fs::remove_file(frozen.worktree.path().join(FILE)).expect("remove");

    let error = frozen.gate().expect_err("drift").to_string();

    assert!(error.contains(FILE) && error.contains("missing"), "{error}");
}

#[test]
fn ensure_clean_names_the_static_line() {
    let outcome = |failed| StaticOutcome {
        failed,
        notes: Vec::new(),
    };

    assert!(ensure_clean(&outcome(0)).is_ok());
    let error = ensure_clean(&outcome(2)).expect_err("gaps");
    assert_eq!(error.to_string(), STATIC_GAPS_LINE);
}
