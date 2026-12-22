//! Contract for `is_sole_standard`: the completion of a sole Standard stage
//! classifies as confirming, and no other store shape does.

use std::collections::BTreeMap;
use std::path::Path;

use tempfile::TempDir;

use crate::fs::stage_store::{is_sole_standard, save_stage};
use crate::host_verify::results::{classify, FullRun, RunClass, StageResults, TreeRef};
use crate::host_verify::JobKind;
use crate::models::stage::{Stage, StageStatus, StageType};

use super::tests::create_test_stage;

fn stage_of(id: &str, stage_type: StageType) -> Stage {
    let mut stage = create_test_stage(id, id, StageStatus::WaitingForDeps);
    stage.stage_type = stage_type;
    stage
}

fn store_with(extra: &[(&'static str, StageType)]) -> TempDir {
    let dir = TempDir::new().expect("Should create temp dir");
    let mut records = vec![
        ("knowledge-bootstrap", StageType::Knowledge),
        ("feature", StageType::Standard),
        ("knowledge-distill", StageType::KnowledgeDistill),
    ];
    records.extend_from_slice(extra);
    for (id, stage_type) in records {
        save_stage(&stage_of(id, stage_type), dir.path()).expect("Should save stage record");
    }
    dir
}

fn confirming_type(work_dir: &Path, stage: &Stage) -> StageType {
    if is_sole_standard(work_dir, stage) {
        StageType::IntegrationVerify
    } else {
        stage.stage_type
    }
}

fn this_tree() -> TreeRef {
    TreeRef {
        head: "head-a".to_string(),
        tree_digest: "digest-a".to_string(),
    }
}

fn other_tree() -> TreeRef {
    TreeRef {
        head: "head-b".to_string(),
        tree_digest: "digest-b".to_string(),
    }
}

fn results_with(full: Option<FullRun>) -> StageResults {
    StageResults {
        base: "base".to_string(),
        checks: BTreeMap::new(),
        full,
    }
}

/// Each result shape with the class the sole stage's completion must take.
fn cases() -> Vec<(&'static str, Option<StageResults>, RunClass)> {
    let this = this_tree();
    let other = other_tree();
    vec![
        ("no recorded results", None, RunClass::Confirming),
        (
            "recorded results without a full run",
            Some(results_with(None)),
            RunClass::Confirming,
        ),
        (
            "full run failed on this tree",
            Some(results_with(Some(FullRun {
                tree: this.clone(),
                passed: false,
            }))),
            RunClass::Confirming,
        ),
        (
            "full run passed on another tree",
            Some(results_with(Some(FullRun {
                tree: other,
                passed: true,
            }))),
            RunClass::Confirming,
        ),
        (
            "full run passed on this tree",
            Some(results_with(Some(FullRun {
                tree: this,
                passed: true,
            }))),
            RunClass::Continued,
        ),
    ]
}

fn assert_fold(sole: &Path, two_standard: &Path, feature: &Stage) {
    let tree = this_tree();
    for (name, results, expected) in cases() {
        let class = classify(
            results.as_ref(),
            confirming_type(sole, feature),
            JobKind::Complete,
            &tree,
            false,
        );
        assert_eq!(class, expected, "sole stage: {name}");

        let class = classify(
            results.as_ref(),
            confirming_type(two_standard, feature),
            JobKind::Complete,
            &tree,
            false,
        );
        assert_ne!(class, RunClass::Confirming, "two standard records: {name}");
    }
}

#[test]
fn sole_stage_completion_confirms_once() {
    let sole = store_with(&[]);
    let feature = stage_of("feature", StageType::Standard);
    assert!(
        is_sole_standard(sole.path(), &feature),
        "feature is the sole standard stage"
    );
    assert!(
        !is_sole_standard(
            sole.path(),
            &stage_of("knowledge-bootstrap", StageType::Knowledge)
        ),
        "a knowledge record is never the sole standard stage"
    );

    let two_standard = store_with(&[("feature-2", StageType::Standard)]);
    let with_verify = store_with(&[("integration-verify", StageType::IntegrationVerify)]);
    let empty = TempDir::new().expect("Should create temp dir");
    for (name, dir) in [
        ("two standard records", &two_standard),
        ("an integration-verify record", &with_verify),
        ("an empty store", &empty),
    ] {
        assert!(
            !is_sole_standard(dir.path(), &feature),
            "feature is not the sole standard stage with {name}"
        );
    }

    assert_fold(sole.path(), two_standard.path(), &feature);
}
