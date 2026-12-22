//! Contracts of the waiting figure, and the archive seeding helpers the contracts of the three
//! setting surfaces share.

use std::path::Path;

use chrono::Duration;
use tempfile::TempDir;

use super::figure_line;
use crate::plan_stats::tests_fixture::{at, finished, run, two_lane_tokens};
use crate::plan_stats::{build, publish, scan_archive, GateStats, Published};

const KEY: &str = "ceilings.check_commands";

/// Publish one finished plan of `project` whose one stage waited `wait_secs` over `gate_jobs`
/// classed jobs. The archive file name sorts by `ordinal`, the highest being the newest.
pub(crate) fn seed_plan(home: &Path, project: &str, ordinal: u32, wait_secs: i64, gate_jobs: u32) {
    publish_plan(
        home,
        project,
        ordinal,
        gates(wait_secs, gate_jobs, gate_jobs),
    );
}

/// Publish the same plan as [`seed_plan`] with no run class and no wait recorded: what a record
/// written before the run classes existed reads as.
pub(crate) fn seed_plan_without_run_classes(
    home: &Path,
    project: &str,
    ordinal: u32,
    gate_jobs: u32,
) {
    publish_plan(home, project, ordinal, gates(0, gate_jobs, 0));
}

/// Seed three plans of the project rooted at `root` (waits 100, 200 and 12 over 5, 6 and 7 jobs)
/// and one newer plan of another project. Returns the line a surface shows for `root`.
pub(crate) fn seed_surface_plans(home: &Path, root: &Path) -> String {
    let project = crate::planning::runtime::project_name(root).expect("project name");
    seed_plan(home, &project, 1, 100, 5);
    seed_plan(home, &project, 2, 200, 6);
    seed_plan(home, &project, 3, 12, 7);
    seed_plan(home, "another-project", 4, 1000, 9);
    format!(
        "gate jobs waited 312 s for a slot over 18 jobs in the last 3 plans of project {project}"
    )
}

/// Gate statistics with every counter that is not named here at its read default.
fn gates(wait_secs: i64, runs: u32, runs_first: u32) -> GateStats {
    serde_json::from_value(serde_json::json!({
        "runs": runs,
        "failed": 0,
        "wall_secs": 60,
        "runs_first": runs_first,
        "wait_secs": wait_secs,
        "criteria_run": 0,
        "criteria_cached": 0,
        "slowest": [],
    }))
    .expect("gate statistics")
}

fn publish_plan(home: &Path, project: &str, ordinal: u32, gates: GateStats) {
    let mut record = build::assemble(
        &run(),
        format!("Seed {ordinal}"),
        vec![finished("a", 0, 60, 60)],
        &two_lane_tokens(),
        &Default::default(),
    )
    .expect("assemble the record");
    let stamp = (at(0) + Duration::minutes(i64::from(ordinal))).format("%Y%m%dT%H%M%SZ");
    record.plan_id = format!("{stamp}-seed-{ordinal}");
    record.project = Some(project.to_string());
    record.stages[0].gates = Some(gates);
    let published = publish(&record, home).expect("publish the record");
    assert!(
        matches!(published, Published::Written(_)),
        "ordinal {ordinal} was already seeded: {published:?}"
    );
}

/// Per archived plan, newest first, whether its stage recorded run classes.
fn run_classes(home: &Path) -> Vec<bool> {
    scan_archive(home, 100)
        .records
        .iter()
        .map(|record| {
            let gates = record.stages[0].gates.as_ref().expect("gate statistics");
            assert!(gates.runs > 0, "a plan with counted jobs");
            gates.has_run_classes()
        })
        .collect()
}

fn alpha_line(home: &Path) -> String {
    figure_line(KEY, home, Some("alpha")).expect("the key has a figure")
}

#[test]
fn figure_counts_the_newest_twenty_plans_of_the_project() {
    let home = TempDir::new().unwrap();
    for ordinal in 1..=25 {
        seed_plan(home.path(), "alpha", ordinal, i64::from(ordinal), 1);
    }
    for ordinal in 26..=30 {
        seed_plan(home.path(), "beta", ordinal, 1000, 1);
    }
    assert_eq!(
        alpha_line(home.path()),
        "gate jobs waited 310 s for a slot over 20 jobs in the last 20 plans of project alpha"
    );
}

#[test]
fn a_planted_wait_cannot_overflow_the_sum() {
    let home = TempDir::new().unwrap();
    for (ordinal, wait_secs) in [(1, i64::MAX), (2, -5), (3, 7)] {
        seed_plan(home.path(), "alpha", ordinal, wait_secs, 1);
    }
    assert_eq!(
        alpha_line(home.path()),
        "gate jobs waited 9007199254740991 s for a slot over 3 jobs in the last 3 plans of \
         project alpha"
    );

    // Below the cap, a negative wait that lowers the total is visible.
    let small = TempDir::new().unwrap();
    seed_plan(small.path(), "alpha", 1, -5, 1);
    seed_plan(small.path(), "alpha", 2, 7, 1);
    assert_eq!(
        alpha_line(small.path()),
        "gate jobs waited 7 s for a slot over 2 jobs in the last 2 plans of project alpha"
    );
}

const VERSION_1_ID: &str = "20261121T080000Z-plan-old-0b8f5d2e-4c1a-4a57-9f6e-2d7c1b3a9e10";

/// A version 1 archive file: no agy series, no run class counter, the retired kept count.
const VERSION_1_RECORD: &str = r#"{"schema_version":1,"plan_id":"20261121T080000Z-plan-old-0b8f5d2e-4c1a-4a57-9f6e-2d7c1b3a9e10","plan_name":"Old plan","project":"alpha","started_at":"2026-11-21T09:00:00Z","ended_at":"2026-11-21T09:10:00Z","wall_secs":600,"execution_secs":600,"totals":{"input":1,"cache_write":2,"cache_read":3,"output":4},"stages":[{"id":"a","name":"A","stage_type":"standard","status":"completed","started_at":"2026-11-21T09:00:00Z","completed_at":"2026-11-21T09:10:00Z","execution_secs":600,"model":"gpt-6","effort":null,"phases":[],"tokens":{"input":1,"cache_write":2,"cache_read":3,"output":4},"gates":{"runs":4,"failed":1,"wall_secs":600,"criteria_run":14,"criteria_cached":5,"criteria_kept":3,"slowest":[]}}],"models":[{"model":"gpt-6","effort":null,"lane":"codex","agents":1,"tokens":{"input":1,"cache_write":2,"cache_read":3,"output":4}}],"working":{"start":1795251600,"bucket_secs":30,"main":[1,2,3],"subagent":[0,1,0],"codex":[0,0,1]}}"#;

#[test]
fn a_record_without_run_classes_is_not_a_measured_zero() {
    let mixed = TempDir::new().unwrap();
    seed_plan(mixed.path(), "alpha", 1, 100, 5);
    seed_plan(mixed.path(), "alpha", 2, 100, 5);
    seed_plan_without_run_classes(mixed.path(), "alpha", 3, 9);
    assert_eq!(run_classes(mixed.path()), [false, true, true]);
    assert_eq!(
        alpha_line(mixed.path()),
        "gate jobs waited 200 s for a slot over 10 jobs in the last 3 plans of project alpha \
         (1 of them recorded no waits)"
    );

    let unrecorded = TempDir::new().unwrap();
    seed_plan_without_run_classes(unrecorded.path(), "alpha", 1, 9);
    seed_plan_without_run_classes(unrecorded.path(), "alpha", 2, 9);
    assert_eq!(
        alpha_line(unrecorded.path()),
        "the last 2 plans of project alpha recorded no waits for a slot"
    );

    let version_1 = TempDir::new().unwrap();
    let archive = version_1.path().join("stats/plans");
    std::fs::create_dir_all(&archive).unwrap();
    let file = archive.join(format!("{VERSION_1_ID}.json"));
    std::fs::write(file, VERSION_1_RECORD).unwrap();
    assert_eq!(run_classes(version_1.path()), [false]);
    assert_eq!(
        alpha_line(version_1.path()),
        "the last plan of project alpha recorded no waits for a slot"
    );
}
