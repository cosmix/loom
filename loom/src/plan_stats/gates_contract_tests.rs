//! Frozen contracts for a stage's gate statistics: the sums `gate_stats`
//! derives from the run history, the optional `gates` key of `StageStats`, and
//! `build` reading the history file the daemon writes.

use chrono::{DateTime, Duration, TimeZone, Utc};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::build::build;
use super::gates::gate_stats;
use super::tests_fixture::{finished, work_dir, PLAN_TABLE};
use super::{GateCriterion, GateStats, StageStats};
use crate::host_verify::history::{record_ended, GateCriterionRun, GateRun};
use crate::host_verify::results::RunClass;
use crate::host_verify::store::{save_current, save_result};
use crate::host_verify::{
    new_job_id, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin,
};
use crate::verify::criteria::CachePolicy;

fn nine() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 21, 9, 0, 0).unwrap()
}

fn criterion(label: &str, passed: bool, ms: Option<u64>, origin: RunOrigin) -> GateCriterionRun {
    GateCriterionRun {
        label: label.to_string(),
        passed,
        duration_ms: ms,
        origin: Some(origin),
        held_pass: false,
        by_name: None,
        unproven: false,
    }
}

fn gate_run(kind: JobKind, state: JobState, secs: i64, criteria: Vec<GateCriterionRun>) -> GateRun {
    GateRun {
        job_id: new_job_id(),
        kind,
        state,
        class: RunClass::First,
        waited_secs: 0,
        started_at: Some(nine()),
        finished_at: Some(nine() + Duration::seconds(secs)),
        criteria,
    }
}

/// A passed check of 200 s, a failed completion of 300 s and a passed completion of 100 s.
fn three_runs() -> Vec<GateRun> {
    use JobKind::{Check, Complete};
    use RunOrigin::{Cached, Kept, Ran};
    vec![
        gate_run(
            Check,
            JobState::Passed,
            200,
            vec![
                criterion("acceptance-0", true, Some(100_000), Ran),
                criterion("acceptance-3", true, Some(90_600), Ran),
            ],
        ),
        gate_run(
            Complete,
            JobState::Failed,
            300,
            vec![
                criterion("acceptance-0", true, Some(5_000), Cached),
                criterion("acceptance-3", false, Some(250_600), Ran),
            ],
        ),
        gate_run(
            Complete,
            JobState::Passed,
            100,
            vec![
                criterion("acceptance-0", true, None, Kept),
                criterion("acceptance-3", true, Some(70_600), Ran),
            ],
        ),
    ]
}

#[test]
fn gate_stats_sums_runs_and_origins() {
    let runs = three_runs();
    let expected = GateStats {
        runs: 3,
        failed: 1,
        wall_secs: 600,
        runs_first: 3,
        runs_continued: 0,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 0,
        criteria_run: 4,
        criteria_cached: 1,
        criteria_held: 1,
        criteria_answered: 0,
        held_pass_secs: 0,
        reruns_by_name: 0,
        tests_by_name: 0,
        reruns_whole: 0,
        reruns_unproven: Some(0),
        slowest: vec![
            GateCriterion {
                label: "acceptance-3".to_string(),
                secs: 411,
                runs: 3,
            },
            GateCriterion {
                label: "acceptance-0".to_string(),
                secs: 100,
                runs: 1,
            },
        ],
        retired_kept: None,
    };
    assert_eq!(gate_stats(&runs), Some(expected));
    assert_eq!(gate_stats(&[]), None);

    let mut unstarted = gate_run(JobKind::Check, JobState::Passed, 50, Vec::new());
    unstarted.started_at = None;
    let stats = gate_stats(&[unstarted]).expect("a run without a start still counts");
    assert_eq!((stats.runs, stats.failed, stats.wall_secs), (1, 0, 0));
}

fn stage_json() -> Value {
    json!({
        "id": "alpha",
        "name": "Alpha",
        "stage_type": "standard",
        "status": "completed",
        "started_at": "2026-11-21T09:00:00Z",
        "completed_at": "2026-11-21T09:10:00Z",
        "execution_secs": 600,
        "model": "opus",
        "effort": null,
        "phases": [],
        "tokens": { "input": 1, "cache_write": 2, "cache_read": 3, "output": 4 }
    })
}

fn gates_json() -> Value {
    json!({
        "runs": 3, "failed": 1, "wall_secs": 600,
        "runs_first": 1, "runs_continued": 1, "runs_confirming": 0,
        "runs_forced": 0, "runs_answered": 1, "wait_secs": 12,
        "criteria_run": 14, "criteria_cached": 5, "criteria_held": 4,
        "criteria_answered": 3, "held_pass_secs": 0,
        "reruns_by_name": 1, "tests_by_name": 2, "reruns_whole": 0,
        "slowest": [{ "label": "acceptance-3", "secs": 410, "runs": 2 }]
    })
}

#[test]
fn record_without_gates_still_parses() {
    let stage: StageStats = serde_json::from_value(stage_json()).unwrap();
    assert_eq!(stage.gates, None);
    let back = serde_json::to_value(&stage).unwrap();
    assert!(
        back.get("gates").is_none(),
        "None must not be written: {back}"
    );
    assert_eq!(back, stage_json());

    let mut with_gates = stage_json();
    with_gates["gates"] = gates_json();
    let parsed: StageStats = serde_json::from_value(with_gates.clone()).unwrap();
    assert_eq!(
        parsed.gates.as_ref().map(|gates| gates.wall_secs),
        Some(600)
    );

    with_gates["gates"]["command"] = json!("cargo test");
    let refused = serde_json::from_value::<StageStats>(with_gates);
    assert!(
        refused.is_err(),
        "an unknown key inside gates must be refused"
    );
}

fn complete_job(stage_id: &str) -> JobRecord {
    JobRecord {
        id: new_job_id(),
        submission_order: 1,
        stage_id: stage_id.to_string(),
        session_id: "session-a".to_string(),
        kind: JobKind::Complete,
        head: "a".repeat(40),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Passed,
        requests: vec!["r1".to_string()],
        queued_at: nine(),
        started_at: Some(nine()),
        finished_at: Some(nine() + Duration::seconds(120)),
        pid: None,
        detail: None,
    }
}

#[test]
fn gate_stats_built_from_history_file() {
    let root = TempDir::new().unwrap();
    let stages = [
        finished("alpha", 0, 600, 600),
        finished("beta", 600, 1200, 600),
    ];
    let work = work_dir(root.path(), PLAN_TABLE, &stages);
    let job = complete_job("alpha");
    save_current(&work, &job).unwrap();
    let outcome = CriterionOutcome {
        label: "acceptance-0".to_string(),
        passed: true,
        summary: "ok".to_string(),
        log: None,
        duration_ms: Some(30_000),
        origin: Some(RunOrigin::Ran),
    };
    let result = JobResult {
        job_id: job.id.clone(),
        head: job.head.clone(),
        passed: true,
        criteria: vec![outcome],
        error: None,
        policy_hash: None,
    };
    save_result(&work, "alpha", &result).unwrap();
    record_ended(&work, &job).unwrap();

    let record = build(&work).unwrap();
    let alpha = record.stages.iter().find(|s| s.id == "alpha").unwrap();
    assert_eq!(alpha.gates.as_ref().map(|gates| gates.runs), Some(1));
    let beta = record.stages.iter().find(|s| s.id == "beta").unwrap();
    assert_eq!(beta.gates, None);
    let json = serde_json::to_value(beta).unwrap();
    assert!(
        json.get("gates").is_none(),
        "a stage without runs has no gates key"
    );
}
