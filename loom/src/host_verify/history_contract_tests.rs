//! Frozen contracts for the gate run history: one line per ended gate job in
//! `<work_dir>/verification/<stage>/history.jsonl`, holding only acceptance
//! outcomes, and a path that never leaves the stage's state directory.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, TimeZone, Utc};
use tempfile::TempDir;

use super::history::{read, record_ended, GateCriterionRun, HISTORY_FILE};
use super::results::RunClass;
use super::store::{save_current, save_result};
use super::{new_job_id, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "alpha";

fn state_root() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let work = dir.path().join(".loom").join("work");
    fs::create_dir_all(&work).unwrap();
    (dir, work)
}

fn nine() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 21, 9, 0, 0).unwrap()
}

fn job(stage_id: &str, kind: JobKind, state: JobState) -> JobRecord {
    JobRecord {
        id: new_job_id(),
        submission_order: 1,
        stage_id: stage_id.to_string(),
        session_id: "session-a".to_string(),
        kind,
        head: "a".repeat(40),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: vec!["r1".to_string()],
        queued_at: nine(),
        started_at: Some(nine()),
        finished_at: Some(nine() + Duration::seconds(90)),
        pid: None,
        detail: None,
    }
}

fn outcome(
    label: &str,
    passed: bool,
    ms: Option<u64>,
    origin: Option<RunOrigin>,
) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary: format!("{label} summary"),
        log: None,
        duration_ms: ms,
        origin,
    }
}

/// Saves `record` as the stage's current job with a result holding `criteria`.
fn save_job(work: &Path, record: &JobRecord, criteria: Vec<CriterionOutcome>) {
    save_current(work, record).unwrap();
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: record.state == JobState::Passed,
        criteria,
        error: None,
        policy_hash: None,
    };
    save_result(work, &record.stage_id, &result).unwrap();
}

fn acceptance_pair() -> Vec<CriterionOutcome> {
    vec![
        outcome("acceptance-0", true, Some(4000), Some(RunOrigin::Ran)),
        outcome("acceptance-1", false, Some(80000), Some(RunOrigin::Ran)),
    ]
}

#[test]
fn history_writes_one_line_per_ended_gate_job() {
    let (_dir, work) = state_root();
    let complete = job(STAGE, JobKind::Complete, JobState::Failed);
    let mut criteria = acceptance_pair();
    criteria.push(outcome("test-integrity", true, None, None));
    save_job(&work, &complete, criteria);
    record_ended(&work, &complete).unwrap();
    record_ended(&work, &complete).unwrap();

    let freeze = job(STAGE, JobKind::Freeze, JobState::Passed);
    save_job(&work, &freeze, acceptance_pair());
    record_ended(&work, &freeze).unwrap();

    let mut contracts = job(STAGE, JobKind::Check, JobState::Passed);
    contracts.contracts = true;
    save_job(&work, &contracts, acceptance_pair());
    record_ended(&work, &contracts).unwrap();

    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1, "exactly one gate run: {runs:?}");
    let run = &runs[0];
    assert_eq!(run.job_id, complete.id);
    assert_eq!(run.kind, JobKind::Complete);
    assert_eq!(run.state, JobState::Failed);
    assert_eq!(run.class, RunClass::First);
    assert_eq!(run.waited_secs, 0);
    assert_eq!(run.started_at, Some(nine()));
    assert_eq!(run.finished_at, Some(nine() + Duration::seconds(90)));
    let expected = vec![
        GateCriterionRun {
            label: "acceptance-0".to_string(),
            passed: true,
            duration_ms: Some(4000),
            origin: Some(RunOrigin::Ran),
            held_pass: false,
            by_name: None,
            unproven: false,
        },
        GateCriterionRun {
            label: "acceptance-1".to_string(),
            passed: false,
            duration_ms: Some(80000),
            origin: Some(RunOrigin::Ran),
            held_pass: false,
            by_name: None,
            unproven: false,
        },
    ];
    assert_eq!(run.criteria, expected);
}

#[test]
fn history_refuses_symlink_and_bad_stage() {
    let (dir, work) = state_root();
    let check = job(STAGE, JobKind::Check, JobState::Passed);
    save_job(&work, &check, acceptance_pair());
    let outside = TempDir::new().unwrap();
    let target = outside.path().join("target.jsonl");
    fs::write(&target, "").unwrap();
    let link = work.join("verification").join(STAGE).join(HISTORY_FILE);
    symlink(&target, &link).unwrap();

    assert!(
        record_ended(&work, &check).is_err(),
        "a symlinked history file must be refused"
    );
    assert_eq!(
        fs::metadata(&target).unwrap().len(),
        0,
        "the link target stays empty"
    );

    let escape = job("../escape", JobKind::Check, JobState::Passed);
    assert!(
        record_ended(&work, &escape).is_err(),
        "an invalid stage id must be refused"
    );
    assert!(!work.join("escape").exists());
    assert!(!work.join("verification").join("escape").exists());
    assert!(!dir.path().join(".loom").join("escape").exists());
}
