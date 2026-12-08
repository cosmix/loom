//! A stage's gate statistics from a hand-built run history.

use chrono::Duration;

use super::gates::gate_stats;
use super::record::{GateCriterion, GateStats};
use super::tests_fixture::at;
use crate::host_verify::history::{GateCriterionRun, GateRun};
use crate::host_verify::{new_job_id, JobKind, JobState, RunOrigin};

fn criterion(index: usize, ms: Option<u64>, origin: Option<RunOrigin>) -> GateCriterionRun {
    GateCriterionRun {
        label: format!("acceptance-{index}"),
        passed: true,
        duration_ms: ms,
        origin,
    }
}

fn run_of(state: JobState, secs: i64, criteria: Vec<GateCriterionRun>) -> GateRun {
    GateRun {
        job_id: new_job_id(),
        kind: JobKind::Complete,
        state,
        started_at: Some(at(0)),
        finished_at: Some(at(0) + Duration::seconds(secs)),
        criteria,
    }
}

/// `count` outcomes of `origin` on labels that carry no duration.
fn untimed(count: usize, origin: RunOrigin) -> Vec<GateCriterionRun> {
    (0..count)
        .map(|_| criterion(0, None, Some(origin)))
        .collect()
}

#[test]
fn the_pinned_example_comes_out_of_its_history() {
    let ran = Some(RunOrigin::Ran);
    let mut first = untimed(12, RunOrigin::Ran);
    first.push(criterion(3, Some(200_000), ran));
    first.extend(untimed(5, RunOrigin::Cached));
    let mut second = untimed(4, RunOrigin::Kept);
    // An outcome without an origin counts as one that ran.
    second.push(criterion(3, Some(210_000), None));
    let runs = [
        run_of(JobState::Passed, 300, first),
        run_of(JobState::Failed, 200, second),
        run_of(JobState::Passed, 100, Vec::new()),
    ];
    let expected = GateStats {
        runs: 3,
        failed: 1,
        wall_secs: 600,
        criteria_run: 14,
        criteria_cached: 5,
        criteria_kept: 4,
        slowest: vec![GateCriterion {
            label: "acceptance-3".to_string(),
            secs: 410,
            runs: 2,
        }],
    };
    assert_eq!(gate_stats(&runs), Some(expected));
}

#[test]
fn a_cancelled_or_interrupted_run_counts_as_failed() {
    let runs = [
        run_of(JobState::Cancelled, 5, Vec::new()),
        run_of(JobState::Interrupted, -5, Vec::new()),
    ];
    let stats = gate_stats(&runs).unwrap();
    assert_eq!((stats.runs, stats.failed, stats.wall_secs), (2, 2, 5));
}

#[test]
fn no_counted_run_gives_no_statistics() {
    assert_eq!(gate_stats(&[]), None);
    let mut freeze = run_of(JobState::Passed, 5, Vec::new());
    freeze.kind = JobKind::Freeze;
    let running = run_of(JobState::Running, 5, Vec::new());
    assert_eq!(gate_stats(&[freeze, running]), None);
}

#[test]
fn slowest_keeps_three_labels_and_orders_ties_by_label() {
    let ran = Some(RunOrigin::Ran);
    let criteria = vec![
        criterion(4, Some(2_000), ran),
        criterion(2, Some(5_000), ran),
        criterion(1, Some(5_000), ran),
        criterion(3, Some(9_000), ran),
    ];
    let stats = gate_stats(&[run_of(JobState::Passed, 30, criteria)]).unwrap();
    let labels: Vec<&str> = stats.slowest.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["acceptance-3", "acceptance-1", "acceptance-2"]);
}

#[test]
fn short_runs_add_up_before_flooring_and_under_a_second_is_left_out() {
    let ran = Some(RunOrigin::Ran);
    let criteria = || {
        vec![
            criterion(0, Some(600), ran),
            criterion(1, Some(300), ran),
            criterion(2, Some(50_000), Some(RunOrigin::Cached)),
        ]
    };
    let runs = [
        run_of(JobState::Passed, 1, criteria()),
        run_of(JobState::Passed, 1, criteria()),
    ];
    let stats = gate_stats(&runs).unwrap();
    let only = GateCriterion {
        label: "acceptance-0".to_string(),
        secs: 1,
        runs: 2,
    };
    assert_eq!(stats.slowest, [only]);
}

#[test]
fn a_planted_label_reaches_neither_the_counts_nor_the_slowest_list() {
    let planted = GateCriterionRun {
        label: "cargo test /home/user".to_string(),
        passed: true,
        duration_ms: Some(9_000),
        origin: Some(RunOrigin::Ran),
    };
    let stats = gate_stats(&[run_of(JobState::Passed, 9, vec![planted])]).unwrap();
    assert_eq!(stats.criteria_run, 0);
    assert!(stats.slowest.is_empty());
}
