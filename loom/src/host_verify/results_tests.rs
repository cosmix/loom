use std::fs;
use std::os::unix::fs::symlink;

use chrono::Utc;
use tempfile::TempDir;

use super::*;
use crate::host_verify::JobRecord;
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "verify-stage";
const BASE: &str = "base";
const JOB: &str = "0123456789abcdef0123456789abcdef";

/// Make job `id`, in `state`, the stage's current job.
fn save_current_job(work_dir: &Path, id: &str, state: JobState) {
    let now = Utc::now();
    let job = JobRecord {
        id: id.to_owned(),
        submission_order: 0,
        stage_id: STAGE.to_owned(),
        session_id: "session".to_owned(),
        kind: JobKind::Check,
        head: "head".to_owned(),
        tree_digest: "digest".to_owned(),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: Vec::new(),
        queued_at: now,
        started_at: Some(now),
        finished_at: None,
        pid: None,
        detail: None,
    };
    store::save_current(work_dir, &job).unwrap();
}

/// Record as the stage's current, running job `JOB`.
fn record(
    work_dir: &Path,
    stage_id: &str,
    base: &str,
    tree: &TreeRef,
    executed: &[ExecutedCheck],
    every_criterion: bool,
) -> Result<()> {
    if validate_id(stage_id).is_ok() {
        save_current_job(work_dir, JOB, JobState::Running);
    }
    super::record(
        work_dir,
        stage_id,
        JOB,
        base,
        tree,
        executed,
        every_criterion,
    )
}

fn tree(head: &str, tree_digest: &str) -> TreeRef {
    TreeRef {
        head: head.to_owned(),
        tree_digest: tree_digest.to_owned(),
    }
}

fn key(index: usize) -> CheckKey {
    CheckKey {
        label: format!("acceptance-{index}"),
        contract: "contract".to_owned(),
        execution: Some("execution".to_owned()),
        holdable: true,
    }
}

fn executed(key: CheckKey, passed: bool, rerun: Rerun) -> ExecutedCheck {
    ExecutedCheck {
        key,
        passed,
        rerun,
        job_id: JOB.to_owned(),
    }
}

#[test]
fn a_continued_run_holds_a_pass_and_runs_a_failure() {
    let root = TempDir::new().unwrap();
    let work_dir = root.path();
    let tree = tree("head", "digest");
    let keys = [key(0), key(1)];
    let run = [
        executed(keys[0].clone(), true, Rerun::Whole),
        executed(keys[1].clone(), false, Rerun::Whole),
    ];
    record(work_dir, STAGE, BASE, &tree, &run, true).unwrap();
    let results = load(work_dir, STAGE, BASE).unwrap().unwrap();
    let held = CheckPlan::Hold(results.checks[&keys[0].label].clone());
    assert_eq!(
        plan_checks(Some(&results), RunClass::Continued, &keys),
        [held.clone(), CheckPlan::Run]
    );
    for class in [RunClass::First, RunClass::Forced, RunClass::Confirming] {
        assert_eq!(
            plan_checks(Some(&results), class, &keys),
            [CheckPlan::Run, CheckPlan::Run]
        );
    }

    let names = vec!["a".to_owned(), "b".to_owned()];
    let failure = executed(keys[1].clone(), false, Rerun::Tests(names.clone()));
    record(work_dir, STAGE, BASE, &tree, &[failure], false).unwrap();
    let results = load(work_dir, STAGE, BASE).unwrap().unwrap();
    for class in [RunClass::Continued, RunClass::Answered] {
        assert_eq!(
            plan_checks(Some(&results), class, &keys),
            [held.clone(), CheckPlan::RunFailed(names.clone())]
        );
    }
}

#[test]
fn a_moved_digest_runs_the_check() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    let original = key(0);
    let passed = executed(original.clone(), true, Rerun::Whole);
    record(root.path(), STAGE, BASE, &tree, &[passed], true).unwrap();
    let results = load(root.path(), STAGE, BASE).unwrap().unwrap();
    let changed = [
        CheckKey {
            contract: "changed".to_owned(),
            ..original.clone()
        },
        CheckKey {
            execution: Some("changed".to_owned()),
            ..original.clone()
        },
        CheckKey {
            execution: None,
            ..original.clone()
        },
        CheckKey {
            holdable: false,
            ..original
        },
    ];
    assert_eq!(
        plan_checks(Some(&results), RunClass::Continued, &changed),
        vec![CheckPlan::Run; changed.len()]
    );
}

#[test]
fn an_integration_verify_completion_confirms_unless_the_tree_passed_whole() {
    let current = tree("head", "digest");
    let full = |tree, passed| Some(FullRun { tree, passed });
    let scenarios = [
        (None, RunClass::Confirming),
        (full(tree("other", "digest"), true), RunClass::Confirming),
        (full(tree("head", "other"), true), RunClass::Confirming),
        (full(current.clone(), false), RunClass::Confirming),
        (full(current.clone(), true), RunClass::Continued),
    ];
    for kind in [JobKind::Complete, JobKind::VerdictComplete] {
        let classify_integration = |results: Option<&StageResults>, forced| {
            classify(
                results,
                StageType::IntegrationVerify,
                kind,
                &current,
                forced,
            )
        };
        assert_eq!(classify_integration(None, false), RunClass::Confirming);
        assert_eq!(classify_integration(None, true), RunClass::Forced);
        for (full, expected) in &scenarios {
            let results = StageResults {
                base: BASE.to_owned(),
                checks: BTreeMap::new(),
                full: full.clone(),
            };
            assert_eq!(classify_integration(Some(&results), false), *expected);
            assert_eq!(classify_integration(Some(&results), true), RunClass::Forced);
            for (stage_type, kind) in [
                (StageType::IntegrationVerify, JobKind::Check),
                (StageType::Standard, kind),
            ] {
                assert_eq!(
                    classify(Some(&results), stage_type, kind, &current, false),
                    RunClass::Continued
                );
                assert_eq!(
                    classify(Some(&results), stage_type, kind, &current, true),
                    RunClass::Forced
                );
            }
        }
    }
}

#[test]
fn a_first_run_is_first_outside_an_integration_verify_completion() {
    let current = tree("head", "digest");
    for (stage_type, kind) in [
        (StageType::Standard, JobKind::Complete),
        (StageType::Standard, JobKind::Check),
        (StageType::IntegrationVerify, JobKind::Check),
    ] {
        assert_eq!(
            classify(None, stage_type, kind, &current, false),
            RunClass::First
        );
    }
}

#[test]
fn only_the_current_running_job_records_results() {
    let root = TempDir::new().unwrap();
    let work_dir = root.path();
    let tree = tree("head", "digest");
    let run = [executed(key(0), true, Rerun::Whole)];
    let recorded = || load(work_dir, STAGE, BASE).unwrap();

    // No current job at all.
    super::record(work_dir, STAGE, JOB, BASE, &tree, &run, true).unwrap();
    assert_eq!(recorded(), None);

    // A current job of another id, then this one no longer running.
    save_current_job(
        work_dir,
        "fedcba9876543210fedcba9876543210",
        JobState::Running,
    );
    super::record(work_dir, STAGE, JOB, BASE, &tree, &run, true).unwrap();
    assert_eq!(recorded(), None);
    for state in [JobState::Cancelled, JobState::Passed, JobState::Queued] {
        save_current_job(work_dir, JOB, state);
        super::record(work_dir, STAGE, JOB, BASE, &tree, &run, true).unwrap();
        assert_eq!(recorded(), None, "{state:?}");
    }

    save_current_job(work_dir, JOB, JobState::Running);
    super::record(work_dir, STAGE, JOB, BASE, &tree, &run, true).unwrap();
    assert!(recorded().is_some());
}

#[test]
fn more_failed_tests_than_the_cap_run_whole() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    let names: Vec<_> = (0..50).map(|index| format!("test-{index}")).collect();
    let rerun = rerun_for(names.clone());
    assert_eq!(rerun, Rerun::Tests(names.clone()));
    let mut over_cap = names;
    over_cap.push("another-test".to_owned());
    assert_eq!(rerun_for(over_cap), Rerun::Whole);
    assert_eq!(rerun_for(Vec::new()), Rerun::Whole);

    let failure = executed(key(0), false, rerun.clone());
    record(root.path(), STAGE, BASE, &tree, &[failure], true).unwrap();
    let results = load(root.path(), STAGE, BASE).unwrap().unwrap();
    assert_eq!(results.checks[&key(0).label].rerun, rerun);
}

#[test]
fn forget_removes_the_record() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    record(root.path(), STAGE, BASE, &tree, &[], true).unwrap();
    assert!(load(root.path(), STAGE, BASE).unwrap().is_some());
    forget(root.path(), STAGE).unwrap();
    assert_eq!(load(root.path(), STAGE, BASE).unwrap(), None);
    forget(root.path(), "absent-stage").unwrap();
}

#[test]
fn a_symlinked_results_file_is_refused() {
    let root = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let target = outside.path().join("outside");
    fs::write(&target, b"sentinel").unwrap();
    let rel = results_path(STAGE).unwrap();
    fs::create_dir_all(root.path().join(rel.parent().unwrap())).unwrap();
    symlink(&target, root.path().join(&rel)).unwrap();

    let tree = tree("head", "digest");
    assert!(record(root.path(), STAGE, BASE, &tree, &[], true).is_err());
    assert!(load(root.path(), STAGE, BASE).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"sentinel");
    assert_eq!(fs::read_link(root.path().join(rel)).unwrap(), target);
}

#[test]
fn a_record_of_another_base_is_ignored_and_replaced() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    let earlier = executed(key(0), true, Rerun::Whole);
    record(root.path(), STAGE, BASE, &tree, &[earlier], true).unwrap();
    assert_eq!(load(root.path(), STAGE, "new-base").unwrap(), None);

    let newer = executed(key(1), true, Rerun::Whole);
    record(root.path(), STAGE, "new-base", &tree, &[newer], false).unwrap();
    let results = load(root.path(), STAGE, "new-base").unwrap().unwrap();
    assert_eq!(results.base, "new-base");
    assert_eq!(results.checks.len(), 1);
    assert!(results.checks.contains_key(&key(1).label));
    assert_eq!(results.full, None);
    assert_eq!(load(root.path(), STAGE, BASE).unwrap(), None);
}

#[test]
fn run_facts_round_trip_and_absent_is_none() {
    let root = TempDir::new().unwrap();
    let work_dir = root.path();
    assert_eq!(load_run_facts(work_dir, STAGE, JOB).unwrap(), None);
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: vec![
            CriterionFact {
                label: key(0).label,
                held_pass: false,
                by_name: Some(2),
                unproven: false,
            },
            CriterionFact {
                label: key(1).label,
                held_pass: false,
                by_name: None,
                unproven: false,
            },
        ],
    };
    save_run_facts(work_dir, STAGE, JOB, &facts).unwrap();
    assert_eq!(load_run_facts(work_dir, STAGE, JOB).unwrap(), Some(facts));
    store::save_job_file(
        work_dir,
        STAGE,
        JOB,
        RUN_FACTS_FILE,
        br#"{"class":"continued","criteria":[{"label":"acceptance-0","held_pass":false}]}"#,
    )
    .unwrap();
    assert!(load_run_facts(work_dir, STAGE, JOB).is_err());
}

#[test]
fn a_unsafe_stage_id_is_refused() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    assert!(load(root.path(), "..", BASE).is_err());
    assert!(record(root.path(), "..", BASE, &tree, &[], true).is_err());
    assert!(forget(root.path(), "..").is_err());
}

#[test]
fn a_partial_run_updates_only_the_executed_checks() {
    let root = TempDir::new().unwrap();
    let first = tree("first", "digest");
    let later = tree("later", "digest");
    let initial = [
        executed(key(0), false, Rerun::Whole),
        executed(key(1), true, Rerun::Whole),
        executed(key(2), true, Rerun::Whole),
    ];
    record(root.path(), STAGE, BASE, &first, &initial, true).unwrap();
    let mut unholdable = key(2);
    unholdable.holdable = false;
    let updates = [
        executed(key(0), true, Rerun::Whole),
        executed(unholdable, true, Rerun::Whole),
    ];
    record(root.path(), STAGE, BASE, &later, &updates, false).unwrap();
    let results = load(root.path(), STAGE, BASE).unwrap().unwrap();
    assert!(results.checks[&key(0).label].passed);
    assert_eq!(results.checks[&key(0).label].tree, later);
    assert_eq!(results.checks[&key(1).label].tree, first);
    assert!(!results.checks.contains_key(&key(2).label));
    assert_eq!(
        results.full,
        Some(FullRun {
            passed: false,
            tree: first,
        })
    );
}

#[test]
fn an_empty_partial_run_leaves_no_record() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    record(root.path(), STAGE, BASE, &tree, &[], false).unwrap();
    assert!(!root.path().join(results_path(STAGE).unwrap()).exists());
}

#[test]
fn a_record_over_the_cap_removes_the_stored_results() {
    let root = TempDir::new().unwrap();
    let tree = tree("head", "digest");
    record(root.path(), STAGE, BASE, &tree, &[], true).unwrap();
    let mut check = key(0);
    check.contract = "x".repeat(RESULTS_MAX_BYTES);
    let large = executed(check, false, Rerun::Whole);
    let error = record(root.path(), STAGE, BASE, &tree, &[large], true).unwrap_err();
    assert!(error.to_string().contains("exceed"));
    assert_eq!(load(root.path(), STAGE, BASE).unwrap(), None);
}

#[test]
fn a_malformed_record_is_ignored_and_replaced() {
    let root = TempDir::new().unwrap();
    let path = root.path().join(results_path(STAGE).unwrap());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, br#"{"base":"base","checks":{}}"#).unwrap();
    assert_eq!(load(root.path(), STAGE, BASE).unwrap(), None);

    let tree = tree("head", "digest");
    record(root.path(), STAGE, BASE, &tree, &[], true).unwrap();
    assert_eq!(
        load(root.path(), STAGE, BASE).unwrap().unwrap().full,
        Some(FullRun { tree, passed: true })
    );
}
