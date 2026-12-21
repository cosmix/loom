//! Contract: a finished run is answered from its record only while the tree,
//! the gate inputs and the target branch are unchanged.

use std::fs;

use chrono::Utc;
use serial_test::serial;

use super::recorded::{remember_run, RECORDED_FROM_FILE};
use super::{submit, Submission, SubmitRequest};
use crate::host_verify::digest::tree_digest;
use crate::host_verify::store;
use crate::host_verify::tests_complete_support::{git, Fixture, SESSION, STAGE};
use crate::host_verify::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::models::stage::StageType;
use crate::verify::criteria::CachePolicy;

fn request<'a>(
    kind: JobKind,
    id: &'a str,
    head: &'a str,
    digest: &'a str,
    cache: CachePolicy,
) -> SubmitRequest<'a> {
    SubmitRequest {
        stage_id: STAGE,
        session_id: SESSION,
        request_id: id,
        kind,
        head,
        tree_digest: digest,
        cache,
        criteria: None,
    }
}

fn outcome(label: &str, passed: bool, origin: RunOrigin) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary: if passed { "held: kept" } else { "failed" }.to_string(),
        log: None,
        duration_ms: Some(1),
        origin: Some(origin),
    }
}

/// A failed, remembered run of `kind` on the fixture's current tree.
fn recorded_failure(fx: &Fixture, kind: JobKind, extra: bool) -> (JobRecord, JobResult) {
    let head = fx.head();
    let digest = tree_digest(&fx.worktree).unwrap();
    let first = request(kind, "r1", &head, &digest, CachePolicy::Use);
    let Submission::Queued(mut source) = submit(&fx.work_dir, &first, Utc::now()).unwrap() else {
        panic!("the first request must queue");
    };
    source.state = JobState::Failed;
    source.started_at = Some(Utc::now());
    source.finished_at = Some(Utc::now());
    store::save_current(&fx.work_dir, &source).unwrap();
    let mut criteria = vec![outcome("acceptance-0", false, RunOrigin::Ran)];
    if extra {
        criteria.push(outcome("acceptance-1", true, RunOrigin::Kept));
    }
    let result = JobResult {
        job_id: source.id.clone(),
        head,
        passed: false,
        criteria,
        error: None,
        policy_hash: None,
    };
    store::save_result(&fx.work_dir, STAGE, &result).unwrap();
    remember_run(&fx.work_dir, &source).unwrap();
    (source, result)
}

fn assert_queued(fx: &Fixture, kind: JobKind, id: &str, cache: CachePolicy) {
    let head = fx.head();
    let digest = tree_digest(&fx.worktree).unwrap();
    let req = request(kind, id, &head, &digest, cache);
    match submit(&fx.work_dir, &req, Utc::now()).unwrap() {
        Submission::Queued(record) => assert_eq!(record.state, JobState::Queued),
        other => panic!("expected Queued, got {other:?}"),
    }
}

#[test]
#[serial]
fn a_recorded_failure_is_not_returned_for_a_changed_tree() {
    let fx = Fixture::new(StageType::Standard, 2);
    recorded_failure(&fx, JobKind::Check, false);
    fs::write(fx.worktree.join("changed.txt"), "new bytes\n").unwrap();
    assert_queued(&fx, JobKind::Check, "r2", CachePolicy::Use);
}

#[test]
#[serial]
fn a_recorded_result_is_not_returned_after_gate_inputs_change() {
    let fx = Fixture::new(StageType::Standard, 2);
    recorded_failure(&fx, JobKind::Check, false);
    let reviews = fx.work_dir.join("reviews").join(STAGE);
    fs::create_dir_all(&reviews).unwrap();
    fs::write(reviews.join("integrity.json"), b"{}").unwrap();
    assert_queued(&fx, JobKind::Check, "r2", CachePolicy::Use);
}

fn memory_note_changes_completion() {
    let fx = Fixture::new(StageType::Standard, 2);
    recorded_failure(&fx, JobKind::Complete, false);
    let memory = fx.work_dir.join("memory");
    fs::create_dir_all(&memory).unwrap();
    let path = memory.join(format!("{STAGE}.md"));
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    text.push_str("- note: x\n");
    fs::write(&path, text).unwrap();
    assert_queued(&fx, JobKind::Complete, "r2", CachePolicy::Use);
}

fn target_move_changes_completion() {
    let fx = Fixture::new(StageType::Standard, 2);
    recorded_failure(&fx, JobKind::Complete, false);
    git(&fx.repo, &["commit", "-q", "--allow-empty", "-m", "moved"]);
    assert_queued(&fx, JobKind::Complete, "r2", CachePolicy::Use);
}

#[test]
#[serial]
fn a_recorded_completion_is_not_returned_after_a_memory_note_or_target_move() {
    memory_note_changes_completion();
    target_move_changes_completion();
}

#[test]
#[serial]
fn a_recorded_result_is_returned_for_an_unchanged_tree() {
    let fx = Fixture::new(StageType::Standard, 2);
    let (source, result) = recorded_failure(&fx, JobKind::Check, true);
    let head = fx.head();
    let digest = tree_digest(&fx.worktree).unwrap();
    let req = request(JobKind::Check, "r2", &head, &digest, CachePolicy::Use);
    let Submission::Joined(record) = submit(&fx.work_dir, &req, Utc::now()).unwrap() else {
        panic!("an unchanged tree must be answered from the record");
    };
    assert_eq!(record.state, JobState::Failed);
    assert_ne!(record.id, source.id);
    assert_eq!(record.requests, vec!["r2".to_string()]);
    let current = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(current.id, record.id);
    let copied = store::load_result(&fx.work_dir, STAGE, &record.id)
        .unwrap()
        .unwrap();
    assert_eq!(copied.criteria.len(), result.criteria.len());
    for (got, want) in copied.criteria.iter().zip(&result.criteria) {
        assert_eq!((&got.label, got.origin), (&want.label, want.origin));
    }
    let bytes = store::load_job_file(&fx.work_dir, STAGE, &record.id, RECORDED_FROM_FILE)
        .unwrap()
        .expect("the recorded-from file is written");
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["job_id"], serde_json::json!(source.id));
}

#[test]
#[serial]
fn a_forced_request_runs_despite_a_record() {
    let fx = Fixture::new(StageType::Standard, 2);
    recorded_failure(&fx, JobKind::Check, false);
    assert_queued(&fx, JobKind::Check, "r2", CachePolicy::Refresh);
}
