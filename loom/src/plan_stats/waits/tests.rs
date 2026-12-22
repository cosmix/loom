use std::fs;
use std::path::Path;

use tempfile::tempdir;

use super::contract_tests::seed_plan;
use super::{figure_for, figure_line, project_of_workspace, recent, Waits, CHECK_COMMANDS};
use crate::models::stage::Stage;
use crate::plan_stats::tests_fixture::{finished, run, two_lane_tokens};
use crate::plan_stats::{archive_path, build, publish, scan_archive, GateStats, PlanStatsRecord};
use crate::user_config::redirect_user_config;

const PROJECT: &str = "p";

fn line(home: &Path) -> String {
    figure_line(CHECK_COMMANDS, home, Some(PROJECT)).expect("the key has a figure")
}

fn plan_record(stages: Vec<Stage>) -> PlanStatsRecord {
    let mut record = build::assemble(
        &run(),
        "Finished plan".to_string(),
        stages,
        &two_lane_tokens(),
        &Default::default(),
    )
    .unwrap();
    record.project = Some(PROJECT.to_string());
    record
}

#[test]
fn a_key_without_a_figure_gives_none() {
    let home = tempdir().unwrap();
    seed_plan(home.path(), PROJECT, 1, 100, 5);
    assert_eq!(
        figure_line("update.check", home.path(), Some(PROJECT)),
        None
    );
}

#[test]
fn no_project_gives_none() {
    let home = tempdir().unwrap();
    assert_eq!(figure_line(CHECK_COMMANDS, home.path(), None), None);
}

#[test]
fn no_finished_plan_of_the_project_says_so() {
    let home = tempdir().unwrap();
    let expected = "no finished plan of this project in the statistics archive yet";
    assert_eq!(line(home.path()), expected);

    seed_plan(home.path(), "another-project", 1, 100, 5);
    assert_eq!(line(home.path()), expected);
}

#[test]
fn the_line_states_the_wait_the_jobs_and_the_plans_counted() {
    let home = tempdir().unwrap();
    seed_plan(home.path(), PROJECT, 1, 100, 5);
    seed_plan(home.path(), PROJECT, 2, 212, 36);
    assert_eq!(
        line(home.path()),
        "gate jobs waited 312 s for a slot over 41 jobs in the last 2 plans of project p"
    );
}

#[test]
fn one_plan_and_one_job_read_in_the_singular() {
    let home = tempdir().unwrap();
    seed_plan(home.path(), PROJECT, 1, 0, 1);
    assert_eq!(
        line(home.path()),
        "gate jobs waited 0 s for a slot over 1 job in the last plan of project p"
    );
}

#[test]
fn a_plan_without_gate_stats_counts_as_a_plan_with_zero_waits() {
    let home = tempdir().unwrap();
    let record = plan_record(vec![finished("a", 0, 60, 60)]);
    assert!(record.stages[0].gates.is_none());
    publish(&record, home.path()).unwrap();
    assert_eq!(
        line(home.path()),
        "gate jobs waited 0 s for a slot over 0 jobs in the last plan of project p"
    );
}

const VERSION_1_ID: &str = "20261121T080000Z-plan-old";
const VERSION_1_RECORD: &str = r#"{
  "schema_version": 1,
  "plan_id": "20261121T080000Z-plan-old",
  "plan_name": "Old plan",
  "project": "p",
  "started_at": "2026-11-21T09:00:00Z",
  "ended_at": "2026-11-21T09:10:00Z",
  "wall_secs": 600,
  "execution_secs": 600,
  "totals": {"input": 1, "cache_write": 2, "cache_read": 3, "output": 4},
  "stages": [{
    "id": "a",
    "name": "A",
    "stage_type": "standard",
    "status": "completed",
    "execution_secs": 600,
    "phases": [],
    "tokens": {"input": 1, "cache_write": 2, "cache_read": 3, "output": 4},
    "gates": {
      "runs": 4,
      "failed": 1,
      "wall_secs": 600,
      "criteria_run": 14,
      "criteria_cached": 5,
      "criteria_kept": 3,
      "slowest": []
    }
  }],
  "models": [],
  "working": {"start": 1795251600, "bucket_secs": 30, "main": [1, 2, 3], "subagent": [0, 1, 0], "codex": [0, 0, 1]}
}"#;

#[test]
fn an_archived_record_from_before_plan_1_counts_as_unrecorded() {
    let home = tempdir().unwrap();
    let path = archive_path(home.path(), VERSION_1_ID);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, VERSION_1_RECORD).unwrap();

    let scan = scan_archive(home.path(), 1);
    let [record] = scan.records.as_slice() else {
        panic!("the archive reader refused the version 1 record");
    };
    let gates = record.stages[0].gates.as_ref().unwrap();
    assert_eq!(gates.runs, 4);
    assert_eq!(gates.retired_kept, Some(3));
    assert!(!gates.has_run_classes());
    assert_eq!(record.working.as_ref().unwrap().agy, [0, 0, 0]);
    assert_eq!(
        recent(home.path(), PROJECT),
        Waits {
            plans: 1,
            unrecorded: 1,
            jobs: 0,
            wait_secs: 0,
        }
    );
}

#[test]
fn a_stage_without_run_classes_adds_no_jobs_and_no_wait() {
    let home = tempdir().unwrap();
    let mut record = plan_record(vec![finished("a", 0, 60, 60), finished("b", 60, 120, 60)]);
    let recorded = GateStats {
        runs: 4,
        failed: 0,
        wall_secs: 60,
        runs_first: 4,
        runs_continued: 0,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 40,
        criteria_run: 0,
        criteria_cached: 0,
        criteria_held: 0,
        criteria_answered: 0,
        held_pass_secs: 0,
        reruns_by_name: 0,
        tests_by_name: 0,
        reruns_whole: 0,
        reruns_unproven: None,
        slowest: Vec::new(),
        retired_kept: None,
    };
    record.stages[0].gates = Some(recorded.clone());
    record.stages[1].gates = Some(GateStats {
        runs: 9,
        runs_first: 0,
        wait_secs: 90,
        ..recorded
    });
    publish(&record, home.path()).unwrap();
    assert_eq!(
        line(home.path()),
        "gate jobs waited 40 s for a slot over 4 jobs in the last plan of project p \
         (1 of them recorded no waits)"
    );
}

#[test]
fn a_file_the_reader_refuses_is_left_out() {
    let home = tempdir().unwrap();
    seed_plan(home.path(), PROJECT, 1, 100, 5);
    let expected = line(home.path());

    fs::write(archive_path(home.path(), "garbage"), "not JSON").unwrap();
    assert_eq!(line(home.path()), expected);
}

#[test]
fn project_of_workspace_names_the_repository_directory() {
    let home = tempdir().unwrap();
    let repo = home.path().join("repo");
    fs::create_dir(&repo).unwrap();
    let work_root = repo.join(".loom/work");
    assert_eq!(project_of_workspace(&work_root).as_deref(), Some("repo"));
    assert_eq!(project_of_workspace(Path::new("/")), None);
}

#[test]
fn figure_for_gives_none_without_a_workspace() {
    let home = tempdir().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    assert_eq!(figure_for(CHECK_COMMANDS, None), None);
}

#[cfg(unix)]
#[test]
fn project_of_workspace_follows_a_worktrees_state_symlink() {
    let home = tempdir().unwrap();
    let repo = home.path().join("repo");
    fs::create_dir_all(repo.join(".loom/work")).unwrap();
    let worktree_loom = repo.join(".worktrees/stage/.loom");
    fs::create_dir_all(&worktree_loom).unwrap();
    let work_root = worktree_loom.join("work");
    std::os::unix::fs::symlink("../../../.loom/work", &work_root).unwrap();
    assert_eq!(project_of_workspace(&work_root).as_deref(), Some("repo"));
}

#[test]
fn a_truncated_scan_without_a_match_claims_only_the_newest_plans() {
    let home = tempdir().unwrap();
    seed_plan(home.path(), PROJECT, 1, 100, 5);
    for ordinal in 2..=201 {
        seed_plan(home.path(), "another-project", ordinal, 1, 1);
    }
    assert_eq!(
        line(home.path()),
        "no finished plan of this project among the newest archived plans"
    );
}

#[test]
fn a_project_name_longer_than_the_reader_keeps_still_matches() {
    let home = tempdir().unwrap();
    let project = "p".repeat(240);
    seed_plan(home.path(), &project, 1, 100, 5);

    assert_eq!(recent(home.path(), &project).plans, 1);
}
