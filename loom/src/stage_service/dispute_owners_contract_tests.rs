//! Contracts `bad-second-owner-writes-nothing` and
//! `two-owners-spend-one-dispute`: an integration-verify stage names the
//! wiring entries of two completed stages in one filing. Every owner is
//! checked before anything is written, and the filing spends one dispute.

use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{handle_dispute_criteria_for_session, Response};
use crate::fs::stage_store::{load_stage, save_stage};
use crate::fs::work_dir::WorkDir;
use crate::models::dispute::{CriterionField, CriterionTarget, DisputeKind, OwnerEntries};
use crate::models::stage::{Stage, StageStatus, StageType, WiringCheck};

const FILING: &str = "verify-all";
const FIRST: &str = "first-owner";
const SECOND: &str = "second-owner";

/// `count` wiring checks.
fn wiring(count: usize) -> Vec<WiringCheck> {
    (0..count)
        .map(|n| WiringCheck {
            source: "src/entry.txt".into(),
            pattern: format!("export_{n}"),
            description: format!("export_{n} is wired"),
            literal: true,
        })
        .collect()
}

/// An executing integration-verify stage with no wiring of its own, and two
/// completed, merged owners: the first with four wiring checks, the second
/// with two. Index 2 is therefore valid for the first owner only.
fn two_owner_plan() -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let state = WorkDir::new(temp.path()).unwrap();
    state.initialize().unwrap();
    let work_dir = state.root().to_path_buf();
    let filing = Stage {
        id: FILING.into(),
        name: FILING.into(),
        status: StageStatus::Executing,
        stage_type: StageType::IntegrationVerify,
        ..Stage::default()
    };
    save_stage(&filing, &work_dir).unwrap();
    for (id, count) in [(FIRST, 4), (SECOND, 2)] {
        let owner = Stage {
            id: id.into(),
            name: id.into(),
            status: StageStatus::Completed,
            merged: true,
            wiring: wiring(count),
            ..Stage::default()
        };
        save_stage(&owner, &work_dir).unwrap();
    }
    (temp, work_dir)
}

/// A wiring dispute over the first owner's `first` and the second's `second`.
fn target(first: Vec<usize>, second: Vec<usize>) -> CriterionTarget {
    CriterionTarget {
        field: CriterionField::Wiring,
        criterion_indices: first,
        owner_stage: Some(FIRST.into()),
        more_owners: vec![OwnerEntries {
            stage: SECOND.into(),
            criterion_indices: second,
        }],
    }
}

fn file(work_dir: &Path, target: CriterionTarget) -> Response {
    handle_dispute_criteria_for_session(
        work_dir,
        FILING,
        target,
        "one rename broke both stages' wiring".into(),
        None,
        None,
        (None, None),
    )
    .unwrap()
}

/// Whether dispute `id` of the filing stage is on disk.
fn dispute_exists(work_dir: &Path, id: &str) -> bool {
    work_dir.join("disputes").join(FILING).join(id).exists()
}

#[test]
fn bad_second_owner_writes_nothing() {
    let (_temp, work_dir) = two_owner_plan();

    let response = file(&work_dir, target(vec![2], vec![2]));

    let Response::Error { message } = response else {
        panic!("the second owner has no wiring entry 2, got {response:?}");
    };
    assert!(message.contains("out of range"), "msg: {message}");
    assert!(message.contains(SECOND), "msg: {message}");
    assert!(!dispute_exists(&work_dir, "1"), "a refused filing wrote");
    let filing = load_stage(FILING, &work_dir).unwrap();
    assert_eq!(filing.dispute_count, 0, "a refused filing spent a dispute");
    assert_eq!(filing.status, StageStatus::Executing);
}

#[test]
fn two_owners_spend_one_dispute() {
    let (_temp, work_dir) = two_owner_plan();
    let filed = target(vec![2, 3], vec![0]);

    let response = file(&work_dir, filed.clone());

    assert!(
        matches!(response, Response::DisputeCreated { id: 1 }),
        "{response:?}"
    );
    let filing = load_stage(FILING, &work_dir).unwrap();
    assert_eq!(filing.dispute_count, 1, "one filing spends one dispute");
    assert_eq!(filing.status, StageStatus::NeedsAdjudication);
    assert!(dispute_exists(&work_dir, "1"));
    assert!(!dispute_exists(&work_dir, "2"), "the filing was split");
    let request = crate::orchestrator::adjudication::read_request(&work_dir, FILING, 1).unwrap();
    assert_eq!(
        request.kind,
        DisputeKind::from_target(filed),
        "the one request names the entries of both owners"
    );
}
