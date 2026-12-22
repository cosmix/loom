//! A stage's gate statistics from a hand-built run history.

use chrono::Duration;

use super::gates::gate_stats;
use super::record::{GateCriterion, GateStats};
use super::tests_fixture::at;
use crate::host_verify::history::{GateCriterionRun, GateRun};
use crate::host_verify::results::RunClass;
use crate::host_verify::{new_job_id, JobKind, JobState, RunOrigin};

fn criterion(index: usize, ms: Option<u64>, origin: Option<RunOrigin>) -> GateCriterionRun {
    GateCriterionRun {
        label: format!("acceptance-{index}"),
        passed: true,
        duration_ms: ms,
        origin,
        held_pass: false,
        by_name: None,
        unproven: false,
    }
}

fn run_of(state: JobState, secs: i64, criteria: Vec<GateCriterionRun>) -> GateRun {
    GateRun {
        job_id: new_job_id(),
        kind: JobKind::Complete,
        state,
        class: RunClass::First,
        waited_secs: 0,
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
    let mut rerun = criterion(3, Some(210_000), None);
    rerun.by_name = Some(2);
    second.push(rerun);
    let mut first_run = run_of(JobState::Passed, 300, first);
    first_run.waited_secs = 5;
    let mut second_run = run_of(JobState::Failed, 200, second);
    second_run.class = RunClass::Continued;
    second_run.waited_secs = 7;
    let mut third_run = run_of(JobState::Passed, 100, untimed(3, RunOrigin::Ran));
    third_run.class = RunClass::Answered;
    let runs = [first_run, second_run, third_run];
    let expected = GateStats {
        runs: 3,
        failed: 1,
        wall_secs: 600,
        runs_first: 1,
        runs_continued: 1,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 1,
        wait_secs: 12,
        criteria_run: 14,
        criteria_cached: 5,
        criteria_held: 4,
        criteria_answered: 3,
        held_pass_secs: 0,
        reruns_by_name: 1,
        tests_by_name: 2,
        reruns_whole: 0,
        reruns_unproven: Some(0),
        slowest: vec![GateCriterion {
            label: "acceptance-3".to_string(),
            secs: 410,
            runs: 2,
        }],
        retired_kept: None,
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
        held_pass: false,
        by_name: None,
        unproven: false,
    };
    let stats = gate_stats(&[run_of(JobState::Passed, 9, vec![planted])]).unwrap();
    assert_eq!(stats.criteria_run, 0);
    assert!(stats.slowest.is_empty());
}

fn held_criterion(index: usize, ms: u64, origin: RunOrigin) -> GateCriterionRun {
    let mut c = criterion(index, Some(ms), Some(origin));
    c.held_pass = true;
    c
}

#[test]
fn held_pass_seconds_are_zero_outside_forced_and_confirming_runs() {
    let mut first = run_of(
        JobState::Passed,
        10,
        vec![criterion(0, Some(2_000), Some(RunOrigin::Ran))],
    );
    first.class = RunClass::First;
    let mut continued = run_of(
        JobState::Passed,
        10,
        vec![criterion(0, Some(2_000), Some(RunOrigin::Ran))],
    );
    continued.class = RunClass::Continued;
    let mut answered = run_of(
        JobState::Passed,
        10,
        vec![criterion(0, Some(2_000), Some(RunOrigin::Ran))],
    );
    answered.class = RunClass::Answered;
    assert_eq!(
        gate_stats(&[first, continued, answered])
            .unwrap()
            .held_pass_secs,
        0
    );

    let mut forced = run_of(
        JobState::Passed,
        10,
        vec![
            held_criterion(0, 3_400, RunOrigin::Ran),
            held_criterion(1, 5_000, RunOrigin::Kept),
        ],
    );
    forced.class = RunClass::Forced;
    let mut confirming = run_of(
        JobState::Passed,
        10,
        vec![held_criterion(2, 1_600, RunOrigin::Ran)],
    );
    confirming.class = RunClass::Confirming;
    assert_eq!(gate_stats(&[forced, confirming]).unwrap().held_pass_secs, 5);
}

#[test]
fn an_answered_job_counts_as_answered() {
    let mut answered = run_of(
        JobState::Passed,
        5,
        vec![
            criterion(0, None, Some(RunOrigin::Ran)),
            criterion(1, None, Some(RunOrigin::Kept)),
        ],
    );
    answered.class = RunClass::Answered;
    let stats = gate_stats(&[answered]).unwrap();
    assert_eq!(stats.runs_answered, 1);
    assert_eq!(stats.criteria_answered, 2);
    assert_eq!(
        (
            stats.criteria_run,
            stats.criteria_cached,
            stats.criteria_held
        ),
        (0, 0, 0)
    );
}

#[test]
fn wait_seconds_come_from_queue_and_start() {
    let mut a = run_of(JobState::Passed, 1, Vec::new());
    a.waited_secs = 5;
    let mut b = run_of(JobState::Passed, 1, Vec::new());
    b.waited_secs = 7;
    let mut c = run_of(JobState::Passed, 1, Vec::new());
    c.waited_secs = -3;
    assert_eq!(gate_stats(&[a, b, c]).unwrap().wait_secs, 12);
}

#[test]
fn a_record_from_before_the_run_classes_still_parses() {
    let old = r#"{"runs":2,"failed":1,"wall_secs":600,"criteria_run":14,"criteria_cached":5,"criteria_kept":3,"slowest":[]}"#;
    let parsed: GateStats = serde_json::from_str(old).unwrap();
    assert_eq!(parsed.retired_kept, Some(3));
    assert_eq!(
        (
            parsed.runs_first,
            parsed.runs_continued,
            parsed.runs_confirming,
            parsed.runs_forced,
            parsed.runs_answered,
            parsed.wait_secs,
            parsed.criteria_held,
            parsed.criteria_answered,
            parsed.held_pass_secs,
            parsed.reruns_by_name,
            parsed.tests_by_name,
            parsed.reruns_whole,
        ),
        (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    );
    assert!(!parsed.has_run_classes());
    let serialized = serde_json::to_string(&parsed).unwrap();
    assert!(!serialized.contains("criteria_kept"), "{serialized}");

    let with_class = GateStats {
        runs: 1,
        runs_first: 1,
        ..parsed.clone()
    };
    assert!(with_class.has_run_classes());
    let zero_runs = GateStats { runs: 0, ..parsed };
    assert!(zero_runs.has_run_classes());

    let unknown = r#"{"runs":2,"failed":1,"wall_secs":600,"criteria_run":14,"criteria_cached":5,"criteria_kept":3,"slowest":[],"extra":1}"#;
    assert!(serde_json::from_str::<GateStats>(unknown).is_err());
}

#[test]
fn a_rerun_on_an_unproven_parser_is_counted_apart() {
    let mut proven = criterion(0, Some(1_000), Some(RunOrigin::Ran));
    proven.by_name = Some(2);
    let mut unproven = criterion(1, Some(1_000), Some(RunOrigin::Ran));
    unproven.by_name = Some(2);
    unproven.unproven = true;
    let whole = criterion(2, Some(1_000), Some(RunOrigin::Ran));
    let mut run = run_of(JobState::Passed, 10, vec![proven, unproven, whole]);
    run.class = RunClass::Continued;

    let stats = gate_stats(&[run]).unwrap();

    assert_eq!(stats.reruns_by_name, 2);
    assert_eq!(stats.tests_by_name, 4);
    assert_eq!(stats.reruns_whole, 1);
    assert_eq!(stats.reruns_unproven, Some(1));
}

#[test]
fn a_record_without_the_counter_reads_as_not_recorded() {
    let plan1 = r#"{"runs":3,"failed":1,"wall_secs":600,"runs_first":1,"runs_continued":1,"runs_confirming":0,"runs_forced":0,"runs_answered":1,"wait_secs":12,"criteria_run":14,"criteria_cached":5,"criteria_held":4,"criteria_answered":3,"held_pass_secs":0,"reruns_by_name":1,"tests_by_name":2,"reruns_whole":0,"slowest":[]}"#;

    let parsed: GateStats = serde_json::from_str(plan1).unwrap();

    assert_eq!(parsed.reruns_unproven, None);
    let serialized = serde_json::to_string(&parsed).unwrap();
    assert!(!serialized.contains("reruns_unproven"), "{serialized}");
}
