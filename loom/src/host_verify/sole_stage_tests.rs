use serial_test::serial;
use tempfile::TempDir;

use super::{
    effective_confirming_type, plan_job, CachePolicy, CheckKey, CriteriaConfig, GateJob, JobKind,
    JobTree, RunClass, StageResults, TreeRef,
};
use crate::fs::stage_store::{create_stage, is_sole_standard};
use crate::host_verify::results::{classify, FullRun};
use crate::host_verify::tests_complete_support::Fixture;
use crate::host_verify::JobState;
use crate::models::stage::{Stage, StageType};

fn stage(id: &str, stage_type: StageType) -> Stage {
    Stage {
        id: id.into(),
        name: id.into(),
        stage_type,
        ..Stage::default()
    }
}

fn store(records: &[&Stage]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for record in records {
        create_stage(record, dir.path()).unwrap();
    }
    dir
}

#[test]
fn a_lone_standard_record_is_the_sole_stage() {
    let knowledge = stage("knowledge", StageType::Knowledge);
    let feature = stage("feature", StageType::Standard);
    let distill = stage("distill", StageType::KnowledgeDistill);
    let dir = store(&[&knowledge, &feature, &distill]);
    assert!(is_sole_standard(dir.path(), &feature));
}

#[test]
fn a_second_standard_record_ends_it() {
    let feature = stage("feature", StageType::Standard);
    let api = stage("api", StageType::Standard);
    let dir = store(&[&feature, &api]);
    assert!(!is_sole_standard(dir.path(), &feature));
    assert!(!is_sole_standard(dir.path(), &api));
}

#[test]
fn an_integration_verify_record_ends_it() {
    let feature = stage("feature", StageType::Standard);
    let verify = stage("verify", StageType::IntegrationVerify);
    let dir = store(&[&feature, &verify]);
    assert!(!is_sole_standard(dir.path(), &feature));
}

#[test]
fn a_non_standard_stage_is_never_the_sole_stage() {
    let knowledge = stage("knowledge", StageType::Knowledge);
    let feature = stage("feature", StageType::Standard);
    let dir = store(&[&knowledge, &feature]);
    assert!(!is_sole_standard(dir.path(), &knowledge));
}

#[test]
fn an_empty_store_is_not_the_sole_stage() {
    let feature = stage("feature", StageType::Standard);
    let dir = store(&[]);
    assert!(!is_sole_standard(dir.path(), &feature));
}

#[test]
fn an_unreadable_store_is_not_the_sole_stage() {
    let feature = stage("feature", StageType::Standard);
    let dir = store(&[]);
    std::fs::write(dir.path().join("stages"), "").unwrap();
    assert!(!is_sole_standard(dir.path(), &feature));
}

#[test]
fn the_sole_stage_completion_classifies_as_confirming_and_a_passed_tree_does_not() {
    let feature = stage("feature", StageType::Standard);
    let dir = store(&[&feature]);
    let effective = effective_confirming_type(dir.path(), &feature);
    let tree = TreeRef {
        head: "head".into(),
        tree_digest: "digest".into(),
    };
    let mut results = StageResults {
        base: "base".into(),
        checks: Default::default(),
        full: None,
    };
    for kind in [JobKind::Complete, JobKind::VerdictComplete] {
        assert_eq!(
            classify(Some(&results), effective, kind, &tree, false),
            RunClass::Confirming
        );
        assert_eq!(
            classify(Some(&results), feature.stage_type, kind, &tree, false),
            RunClass::Continued
        );
    }
    assert_eq!(
        classify(None, effective, JobKind::Check, &tree, false),
        RunClass::First
    );
    assert_eq!(
        classify(Some(&results), effective, JobKind::Check, &tree, false),
        RunClass::Continued
    );
    results.full = Some(FullRun {
        tree: tree.clone(),
        passed: true,
    });
    for kind in [JobKind::Complete, JobKind::VerdictComplete] {
        assert_eq!(
            classify(Some(&results), effective, kind, &tree, false),
            RunClass::Continued
        );
    }
}

#[test]
#[serial]
fn a_sole_stage_confirms_when_a_passed_tree_lacks_current_holds() {
    let fixture = Fixture::new(StageType::Standard, 2);
    let feature = fixture.load_stage();
    let job_tree = JobTree::resolve(&feature, &fixture.work_dir).unwrap();
    let record = fixture.record(JobKind::Complete, JobState::Running);
    let tree = TreeRef {
        head: record.head.clone(),
        tree_digest: record.tree_digest.clone(),
    };
    let job = GateJob {
        work_dir: &fixture.work_dir,
        stage: &feature,
        tree: &job_tree,
        record: &record,
        config: &CriteriaConfig::default(),
        cache: CachePolicy::Use,
    };
    let results = StageResults {
        base: "base".into(),
        checks: Default::default(),
        full: Some(FullRun {
            tree: tree.clone(),
            passed: true,
        }),
    };
    let keys = [CheckKey {
        label: "acceptance-0".into(),
        contract: "contract".into(),
        execution: Some("execution".into()),
        holdable: true,
    }];

    let (class, _) = plan_job(&job, Some(&results), &tree, &keys);
    assert_eq!(class, RunClass::Confirming);
}
