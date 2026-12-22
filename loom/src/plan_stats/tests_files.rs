//! The files: archive, current copy, run identity and the finish sequence.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::record::{PlanStatsRecord, StageStats};
use super::tests_fixture::*;
use super::{
    file_name, finish_plan, loom_home, publish, read_archived, read_current, remove_current,
    stamp_new_run, write_current, Published, CURRENT_FILE,
};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::user_config::redirect_user_config;
use crate::verify::review::store::{write_round, ReviewRound, RECORD_VERSION};

fn record_with(plan_name: &str) -> PlanStatsRecord {
    let mut record = super::build::assemble(
        &run(),
        plan_name.to_string(),
        vec![finished("a", 0, 60, 60)],
        &two_lane_tokens(),
        &Default::default(),
    )
    .unwrap();
    record.plan_id = PLAN_ID.to_string();
    record
}

fn finished_state(root: &Path) -> PathBuf {
    work_dir(
        root,
        PLAN_TABLE,
        &[finished("a", 0, 60, 60), stage("b", StageStatus::Skipped)],
    )
}

fn write_text(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_file_name_is_the_plan_id_made_safe_and_bounded() {
    assert_eq!(file_name(&record_with("x")), format!("{PLAN_ID}.json"));
    let mut record = record_with("x");
    record.plan_id = "../../etc/pass wd\u{202e}".to_string();
    assert_eq!(file_name(&record), "------etc-pass-wd-.json");
    record.plan_id = "a".repeat(1_000);
    assert_eq!(file_name(&record).len(), 128 + ".json".len());
    record.plan_id = String::new();
    assert_eq!(file_name(&record), "plan.json");
}

#[test]
fn publish_creates_a_private_archive_and_keeps_the_first_record() {
    use std::os::unix::fs::PermissionsExt;
    let home = TempDir::new().unwrap();
    let first = record_with("First");
    let Published::Written(path) = publish(&first, home.path()).unwrap() else {
        panic!("the first publish writes");
    };
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    let second = record_with("Second");
    assert_eq!(
        publish(&second, home.path()).unwrap(),
        Published::AlreadyPublished(path.clone())
    );
    let kept = PlanStatsRecord::from_json(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(kept.plan_name, "First");
}

#[test]
fn an_unreadable_or_unrelated_archive_file_is_reported_and_left_alone() {
    let home = TempDir::new().unwrap();
    let record = record_with("x");
    let Published::Written(path) = publish(&record, home.path()).unwrap() else {
        panic!("first publish writes");
    };
    for planted in ["not json", "{}"] {
        write_text(&path, planted);
        assert!(publish(&record, home.path()).is_err(), "{planted}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), planted);
    }
    let mut other = record_with("other");
    other.plan_id = "20261121T080000Z-other-run".to_string();
    write_text(&path, &String::from_utf8(other.to_json().unwrap()).unwrap());
    assert!(
        publish(&record, home.path()).is_err(),
        "another run's record"
    );
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(home.path().join("elsewhere"), &path).unwrap();
    assert!(
        publish(&record, home.path()).is_err(),
        "a symlinked archive file"
    );
    assert!(!home.path().join("elsewhere").exists());
}

#[test]
fn an_oversized_record_is_refused_before_anything_is_written() {
    let home = TempDir::new().unwrap();
    let mut record = record_with("x");
    record.plan_name = "n".repeat(super::MAX_RECORD_BYTES);
    assert!(publish(&record, home.path()).is_err());
    assert!(!home.path().join("stats").exists());
}

#[test]
fn the_current_copy_round_trips_and_is_removed_idempotently() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let record = record_with("Demo plan");
    assert_eq!(read_current(&work_dir), None, "nothing written yet");
    write_current(&work_dir, &record).unwrap();
    assert_eq!(read_current(&work_dir), Some(record));
    remove_current(&work_dir).unwrap();
    remove_current(&work_dir).unwrap();
    assert_eq!(read_current(&work_dir), None);
}

#[test]
fn a_stale_or_foreign_current_copy_is_not_shown() {
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let mut record = record_with("Demo plan");
    record.plan_id = "20250101T000000Z-old-0b8f5d2e-4c1a-4a57-9f6e-2d7c1b3a9e11".to_string();
    write_current(&work_dir, &record).unwrap();
    assert_eq!(read_current(&work_dir), None, "an earlier run's record");

    write_current(&work_dir, &record_with("Demo plan")).unwrap();
    assert!(read_current(&work_dir).is_some());
    update_stage("a", &work_dir, |stage| {
        stage.status = StageStatus::Queued;
        Ok(())
    })
    .unwrap();
    assert_eq!(
        read_current(&work_dir),
        None,
        "a reset stage reopens the plan"
    );
}

#[test]
fn a_planted_current_copy_is_bounded_checked_and_neutralized() {
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let path = work_dir.join(CURRENT_FILE);
    write_text(&path, &"x".repeat(super::MAX_RECORD_BYTES + 1));
    assert_eq!(read_current(&work_dir), None, "over the bound");
    write_text(&path, "{\"schema_version\":1}");
    assert_eq!(read_current(&work_dir), None, "not a record");

    let mut record = record_with("Demo\u{1b}[2J \u{202e}plan");
    record.stages[0].name = "evil\u{0}\u{202e}name".to_string();
    record.stages[0].model = Some("m\nodel".to_string());
    record.wall_secs = i64::MAX;
    record.execution_secs = -7;
    record.totals.cache_read = u64::MAX;
    record.stages[0].tokens.output = u64::MAX;
    record.models[0].tokens.input = u64::MAX;
    write_current(&work_dir, &record).unwrap();
    let shown = read_current(&work_dir).expect("a planted record of the run still reads");
    let limit = (1i64 << 53) - 1;
    assert!(!shown.plan_name.chars().any(char::is_control));
    assert!(!shown.plan_name.contains('\u{202e}'));
    assert!(!shown.stages[0].name.contains(['\u{0}', '\u{202e}']));
    assert!(!shown.stages[0].model.as_deref().unwrap().contains('\n'));
    assert_eq!((shown.wall_secs, shown.execution_secs), (limit, 0));
    assert_eq!(shown.totals.cache_read, limit as u64);
    assert_eq!(shown.stages[0].tokens.output, limit as u64);
    assert_eq!(shown.models[0].tokens.input, limit as u64);
}

fn slowest(label: &str, secs: i64) -> super::record::GateCriterion {
    super::record::GateCriterion {
        label: label.to_string(),
        secs,
        runs: 1,
    }
}

#[test]
fn a_planted_gate_record_is_clamped_trimmed_and_keeps_only_acceptance_labels() {
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let mut record = record_with("Demo plan");
    record.stages[0].gates = Some(super::record::GateStats {
        runs: 2,
        failed: 1,
        wall_secs: i64::MAX,
        runs_first: 0,
        runs_continued: 0,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 0,
        criteria_run: 5,
        criteria_cached: 0,
        criteria_held: 0,
        criteria_answered: 0,
        held_pass_secs: 0,
        reruns_by_name: 0,
        tests_by_name: 0,
        reruns_whole: 0,
        reruns_unproven: None,
        // Five entries: a label the build never writes comes first and would take a slot.
        slowest: vec![
            slowest("evil\u{1b}[2J\u{202e}label", 99),
            slowest("acceptance-0", i64::MAX),
            slowest("acceptance-1", -5),
            slowest("acceptance-2", 40),
            slowest("acceptance-3", 30),
        ],
        retired_kept: None,
    });
    write_current(&work_dir, &record).unwrap();

    let shown = read_current(&work_dir).expect("a planted record of the run still reads");

    let gates = shown.stages[0].gates.as_ref().expect("the gates stay");
    assert_eq!(gates.wall_secs, (1i64 << 53) - 1);
    let kept: Vec<_> = gates.slowest.iter().map(|c| (&*c.label, c.secs)).collect();
    assert_eq!(
        kept,
        [
            ("acceptance-0", (1i64 << 53) - 1),
            ("acceptance-1", 0),
            ("acceptance-2", 40)
        ]
    );
}

#[test]
fn a_planted_current_copy_with_names_the_build_never_writes_is_not_shown() {
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let plant = |edit: &dyn Fn(&mut super::PlanStatsRecord)| {
        let mut record = record_with("Demo plan");
        edit(&mut record);
        write_current(&work_dir, &record).unwrap();
        read_current(&work_dir)
    };
    assert!(plant(&|_| {}).is_some(), "the unedited record reads");
    assert_eq!(plant(&|r| r.models[0].lane = "x".to_string()), None, "lane");
    assert_eq!(plant(&|r| r.stages[0].status = "bogus".to_string()), None);
    assert_eq!(
        plant(&|r| r.stages[0].status = "pending".to_string()),
        None,
        "an alias is not the serialized name"
    );
    assert_eq!(plant(&|r| r.stages[0].stage_type = "x".to_string()), None);
}

#[test]
fn a_planted_current_copy_with_a_time_in_the_year_10000_is_not_shown() {
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let mut record = record_with("Demo plan");
    record.ended_at = chrono::DateTime::from_timestamp(253_402_300_800, 0).unwrap();
    write_current(&work_dir, &record).unwrap();
    assert_eq!(read_current(&work_dir), None);
}

#[test]
fn a_symlinked_current_copy_is_not_followed() {
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let elsewhere = root.path().join("elsewhere.json");
    write_text(
        &elsewhere,
        &String::from_utf8(record_with("x").to_json().unwrap()).unwrap(),
    );
    std::os::unix::fs::symlink(&elsewhere, work_dir.join(CURRENT_FILE)).unwrap();
    assert_eq!(read_current(&work_dir), None);
}

#[test]
fn two_initializations_of_one_plan_file_archive_separately() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let mut files = Vec::new();
    for _ in 0..2 {
        let root = TempDir::new().unwrap();
        let mut table = toml_edit::Table::new();
        table["source_path"] = toml_edit::value("doc/plans/IN_PROGRESS-PLAN-demo.md");
        stamp_new_run(&mut table, "doc/plans/IN_PROGRESS-PLAN-demo.md");
        let config = format!("[plan]\nplan_name = \"Demo\"\n{table}");
        let work_dir = work_dir(root.path(), &config, &[finished("a", 0, 60, 60)]);
        let Published::Written(path) = finish_plan(&work_dir).unwrap() else {
            panic!("a new run writes its own archive");
        };
        files.push(path);
    }
    assert_ne!(files[0], files[1]);
    assert_eq!(
        std::fs::read_dir(home.path().join("stats/plans"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn the_archive_name_survives_a_plan_rename_and_a_restart() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let Published::Written(first) = finish_plan(&work_dir).unwrap() else {
        panic!("first finish writes");
    };
    assert!(
        first.ends_with(format!("{PLAN_ID}.json")),
        "{}",
        first.display()
    );
    let renamed = PLAN_TABLE
        .replace("IN_PROGRESS-PLAN-demo", "DONE-PLAN-renamed")
        .replace("Demo plan", "Renamed plan");
    write_text(&work_dir.join("config.toml"), &renamed);
    assert_eq!(
        finish_plan(&work_dir).unwrap(),
        Published::AlreadyPublished(first)
    );
}

#[test]
fn a_retry_replaces_a_stale_current_copy_with_the_archive() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let Published::Written(archive) = finish_plan(&work_dir).unwrap() else {
        panic!("first finish writes");
    };
    let mut stale = record_with("Stale");
    stale.plan_id = "old".to_string();
    write_current(&work_dir, &stale).unwrap();
    assert!(matches!(
        finish_plan(&work_dir).unwrap(),
        Published::AlreadyPublished(_)
    ));
    let current = read_current(&work_dir).expect("repaired");
    let archived = PlanStatsRecord::from_json(&std::fs::read(archive).unwrap()).unwrap();
    assert_eq!(current, archived);
    assert_eq!(current.plan_name, "Demo plan");
}

#[test]
fn concurrent_finishes_publish_one_archive() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = finished_state(root.path());
    let dir = loom_home().unwrap();
    let results: Vec<Published> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let (dir, work_dir) = (dir.clone(), work_dir.clone());
                scope.spawn(move || {
                    // The redirect is per thread; each finisher archives under the same home.
                    let _redirect = redirect_user_config(dir.join("config.toml"));
                    finish_plan(&work_dir).unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let written = results
        .iter()
        .filter(|r| matches!(r, Published::Written(_)))
        .count();
    assert_eq!(written, 1, "{results:?}");
    assert_eq!(
        std::fs::read_dir(home.path().join("stats/plans"))
            .unwrap()
            .count(),
        1
    );
    assert!(read_current(&work_dir).is_some());
}

#[test]
fn an_incomplete_plan_archives_but_shows_no_overview() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let running = Stage {
        started_at: Some(at(0)),
        ..stage("c", StageStatus::Executing)
    };
    let work_dir = work_dir(
        root.path(),
        PLAN_TABLE,
        &[finished("a", 0, 60, 60), running],
    );
    assert!(matches!(
        finish_plan(&work_dir).unwrap(),
        Published::Written(_)
    ));
    assert_eq!(read_current(&work_dir), None, "a stage is still in play");
}

#[test]
fn an_all_skipped_plan_archives_with_no_duration() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = work_dir(
        root.path(),
        PLAN_TABLE,
        &[
            stage("a", StageStatus::Skipped),
            stage("b", StageStatus::Skipped),
        ],
    );
    assert!(matches!(
        finish_plan(&work_dir).unwrap(),
        Published::Written(_)
    ));
    let record = read_current(&work_dir).expect("all stages are terminal");
    assert_eq!((record.wall_secs, record.execution_secs), (0, 0));
    assert_eq!(record.started_at, record.ended_at);
    assert_eq!(record.skipped_count(), 2);
    assert_eq!(record.completed_count(), 0);
}

#[test]
fn a_built_record_names_its_project_and_an_unnamed_one_keeps_the_old_shape() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("my project");
    let work_dir = finished_state(&root);
    let record = super::build::build(&work_dir).unwrap();
    assert_eq!(record.project.as_deref(), Some("my_project"));

    let unnamed = record_with("x");
    assert_eq!(unnamed.project, None);
    let json = unnamed.to_json().unwrap();
    assert!(!String::from_utf8_lossy(&json).contains("\"project\""));
    assert_eq!(PlanStatsRecord::from_json(&json).unwrap(), unnamed);
}

#[test]
fn a_built_record_reads_the_gate_history_and_leaves_out_an_unreadable_one() {
    let temp = TempDir::new().unwrap();
    let work_dir = finished_state(temp.path());
    let line = r#"{"job_id":"j1","kind":"check","state":"failed","class":"first","waited_secs":0,"started_at":"2026-11-21T09:00:00Z","finished_at":"2026-11-21T09:01:30Z","criteria":[]}"#;
    for id in ["a", "b"] {
        std::fs::create_dir_all(work_dir.join("verification").join(id)).unwrap();
    }
    write_text(
        &work_dir.join("verification/a/history.jsonl"),
        &format!("{line}\n"),
    );
    // A directory where the file belongs cannot be read.
    std::fs::create_dir(work_dir.join("verification/b/history.jsonl")).unwrap();

    let record = super::build::build(&work_dir).unwrap();

    let of = |id: &str| record.stages.iter().find(|s| s.id == id).unwrap();
    let gates = of("a").gates.as_ref().expect("the history is read");
    assert_eq!((gates.runs, gates.failed, gates.wall_secs), (1, 1, 90));
    assert_eq!(of("b").gates, None);
}

#[test]
fn a_run_without_a_stats_identity_gets_one_that_a_retry_reuses() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let old_table =
        "[plan]\nsource_path = \"doc/plans/IN_PROGRESS-PLAN-old.md\"\nplan_name = \"Old\"\n";
    let work_dir = work_dir(root.path(), old_table, &[finished("a", 0, 60, 60)]);
    let Published::Written(first) = finish_plan(&work_dir).unwrap() else {
        panic!("first finish writes");
    };
    assert!(first.to_string_lossy().contains("-plan-old-"));
    std::fs::remove_file(work_dir.join(CURRENT_FILE)).unwrap();
    assert_eq!(
        finish_plan(&work_dir).unwrap(),
        Published::AlreadyPublished(first)
    );
}

const VERSION_1_RECORD: &str = r#"{"schema_version":1,"plan_id":"20261121T080000Z-plan-demo-0b8f5d2e-4c1a-4a57-9f6e-2d7c1b3a9e10","plan_name":"Old plan","started_at":"2026-11-21T09:00:00Z","ended_at":"2026-11-21T09:10:00Z","wall_secs":600,"execution_secs":600,"totals":{"input":1,"cache_write":2,"cache_read":3,"output":4},"stages":[{"id":"a","name":"A","stage_type":"standard","status":"completed","started_at":"2026-11-21T09:00:00Z","completed_at":"2026-11-21T09:10:00Z","execution_secs":600,"model":"gpt-6","effort":null,"phases":[],"tokens":{"input":1,"cache_write":2,"cache_read":3,"output":4},"gates":{"runs":2,"failed":1,"wall_secs":600,"criteria_run":14,"criteria_cached":5,"criteria_kept":3,"slowest":[]}}],"models":[{"model":"gpt-6","effort":null,"lane":"codex","agents":1,"tokens":{"input":1,"cache_write":2,"cache_read":3,"output":4}}],"working":{"start":1795251600,"bucket_secs":30,"main":[1,2,3],"subagent":[0,1,0],"codex":[0,0,1]}}"#;

/// The gate figures a version 1 record lacks read as zero, and its retired
/// kept count is carried apart.
fn assert_version_1_gates_are_unrecorded(read: &PlanStatsRecord) {
    let gates = read.stages[0].gates.as_ref().unwrap();
    assert_eq!(gates.retired_kept, Some(3));
    assert_eq!(
        (
            gates.runs_first,
            gates.runs_continued,
            gates.runs_confirming,
            gates.runs_forced,
            gates.runs_answered,
            gates.wait_secs,
            gates.criteria_held,
            gates.criteria_answered,
            gates.held_pass_secs,
            gates.reruns_by_name,
            gates.tests_by_name,
            gates.reruns_whole,
        ),
        (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    );
    assert!(!gates.has_run_classes());
}

#[test]
fn a_version_1_record_reads_in_the_current_shape() {
    let home = TempDir::new().unwrap();
    let archive = home.path().join("stats/plans");
    std::fs::create_dir_all(&archive).unwrap();
    let path = archive.join(format!("{PLAN_ID}.json"));
    write_text(&path, VERSION_1_RECORD);

    let read = super::read_archived(home.path(), PLAN_ID).expect("version 1 record reads");
    assert_eq!(read.schema_version, super::SCHEMA_VERSION);
    assert_eq!(read.working.as_ref().unwrap().agy, [0, 0, 0]);
    assert_version_1_gates_are_unrecorded(&read);

    let scan = super::scan_archive(home.path(), 10);
    assert_eq!((scan.records.len(), scan.unsupported), (1, 0));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), VERSION_1_RECORD);

    let value = serde_json::to_value(&read).unwrap();
    assert_eq!(value["schema_version"], super::SCHEMA_VERSION);
    assert!(value["stages"][0]["gates"].get("criteria_kept").is_none());

    let zero_id = "20261121T080000Z-zero-00000000";
    let future_id = "20261121T100000Z-future-00000000";
    let with_ver = |id: &str, v: u32| {
        VERSION_1_RECORD
            .replace("\"schema_version\":1", &format!("\"schema_version\":{v}"))
            .replace(PLAN_ID, id)
    };
    write_text(
        &archive.join(format!("{zero_id}.json")),
        &with_ver(zero_id, 0),
    );
    write_text(
        &archive.join(format!("{future_id}.json")),
        &with_ver(future_id, super::SCHEMA_VERSION + 1),
    );
    let second = super::scan_archive(home.path(), 10);
    assert_eq!((second.records.len(), second.unsupported), (1, 2));
}

fn sample_round(round: u32, scope: Option<Vec<String>>, malformed: Option<String>) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round,
        agent_id: "reviewer".to_string(),
        harvested_at: at(i64::from(round)),
        fingerprint: format!("sha256:{}", "0".repeat(64)),
        base: "main".to_string(),
        behaviour: BTreeMap::new(),
        files: BTreeMap::from([("src/a.txt".to_string(), "0".repeat(64))]),
        scope,
        malformed,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

fn mark_git_root(root: &Path) {
    std::fs::create_dir_all(root.join(".git")).unwrap();
    write_text(&root.join(".git/HEAD"), "ref: refs/heads/main\n");
}

fn alpha_beta_work_dir(root: &Path) -> PathBuf {
    work_dir(
        root,
        PLAN_TABLE,
        &[finished("alpha", 0, 60, 60), finished("beta", 60, 120, 60)],
    )
}

fn stage_by_id<'a>(record: &'a PlanStatsRecord, id: &str) -> &'a StageStats {
    record
        .stages
        .iter()
        .find(|stage| stage.id == id)
        .unwrap_or_else(|| panic!("missing stage '{id}'"))
}

#[test]
fn build_counts_the_well_formed_rounds_of_each_stage() {
    let root = TempDir::new().unwrap();
    let work_dir = alpha_beta_work_dir(root.path());
    write_round(&work_dir, "alpha", &sample_round(1, None, None)).unwrap();
    write_round(
        &work_dir,
        "alpha",
        &sample_round(2, Some(vec!["src/a.txt".to_string()]), None),
    )
    .unwrap();
    write_round(
        &work_dir,
        "alpha",
        &sample_round(3, None, Some("missing review block".to_string())),
    )
    .unwrap();

    let record = super::build::build(&work_dir).unwrap();

    assert_eq!(stage_by_id(&record, "alpha").review_rounds, Some(2));
    assert_eq!(stage_by_id(&record, "beta").review_rounds, Some(0));
}

#[test]
fn an_unreadable_review_store_leaves_the_stage_unrecorded() {
    let root = TempDir::new().unwrap();
    let work_dir = alpha_beta_work_dir(root.path());
    let alpha_dir = work_dir.join("reviews/alpha");
    std::fs::create_dir_all(&alpha_dir).unwrap();
    write_text(&alpha_dir.join("round-1.json"), "{not json");
    write_round(&work_dir, "beta", &sample_round(1, None, None)).unwrap();
    write_round(&work_dir, "beta", &sample_round(2, None, None)).unwrap();

    let record = super::build::build(&work_dir).unwrap();

    assert_eq!(stage_by_id(&record, "alpha").review_rounds, None);
    assert_eq!(stage_by_id(&record, "beta").review_rounds, Some(2));
}

#[test]
fn build_records_the_detected_languages_of_the_project() {
    let polyglot = TempDir::new().unwrap();
    mark_git_root(polyglot.path());
    write_text(
        &polyglot.path().join("Cargo.toml"),
        "[package]\nname = \"p\"\n",
    );
    write_text(&polyglot.path().join("go.mod"), "module example.com/p\n");
    let record = super::build::build(&alpha_beta_work_dir(polyglot.path())).unwrap();
    assert_eq!(
        record.languages,
        Some(vec!["golang".to_string(), "rust".to_string()])
    );

    let empty = TempDir::new().unwrap();
    mark_git_root(empty.path());
    let record = super::build::build(&alpha_beta_work_dir(empty.path())).unwrap();
    assert_eq!(record.languages, Some(Vec::new()));

    let docker_only = TempDir::new().unwrap();
    mark_git_root(docker_only.path());
    write_text(&docker_only.path().join("Dockerfile"), "FROM scratch\n");
    let record = super::build::build(&alpha_beta_work_dir(docker_only.path())).unwrap();
    assert_eq!(record.languages, Some(Vec::new()));
}

#[test]
fn build_records_no_languages_when_a_truncated_scan_found_none() {
    let deep = TempDir::new().unwrap();
    mark_git_root(deep.path());
    // Deeper than the project scan descends, which marks the scan truncated.
    std::fs::create_dir_all(deep.path().join("a/b/c/d/e/f/g/h/i/j")).unwrap();
    let work_dir = alpha_beta_work_dir(deep.path());
    let record = super::build::build(&work_dir).unwrap();
    assert_eq!(record.languages, None);

    write_text(&deep.path().join("go.mod"), "module example.com/p\n");
    let record = super::build::build(&work_dir).unwrap();
    assert_eq!(record.languages, Some(vec!["golang".to_string()]));
}

#[test]
fn review_rounds_and_languages_survive_the_archive_round_trip() {
    let home = TempDir::new().unwrap();
    let root = TempDir::new().unwrap();
    mark_git_root(root.path());
    write_text(&root.path().join("Cargo.toml"), "[package]\nname = \"p\"\n");
    write_text(&root.path().join("go.mod"), "module example.com/p\n");
    let work_dir = alpha_beta_work_dir(root.path());
    write_round(&work_dir, "alpha", &sample_round(1, None, None)).unwrap();

    let built = super::build::build(&work_dir).unwrap();
    assert_eq!(stage_by_id(&built, "alpha").review_rounds, Some(1));
    assert_eq!(stage_by_id(&built, "beta").review_rounds, Some(0));
    assert_eq!(
        built.languages,
        Some(vec!["golang".to_string(), "rust".to_string()])
    );

    publish(&built, home.path()).unwrap();
    let archived = read_archived(home.path(), &built.plan_id).expect("archived record reads");
    assert_eq!(archived, built);
}

#[test]
fn a_record_written_before_the_fields_still_reads() {
    let before = VERSION_1_RECORD.replace(
        "\"schema_version\":1",
        &format!("\"schema_version\":{}", super::SCHEMA_VERSION),
    );
    let parsed = PlanStatsRecord::from_json(before.as_bytes()).unwrap();
    assert_eq!(parsed.schema_version, super::SCHEMA_VERSION);
    assert_eq!(parsed.languages, None);
    assert_eq!(parsed.stages[0].review_rounds, None);

    let encoded = serde_json::to_value(&parsed).unwrap();
    assert!(encoded.get("languages").is_none());
    assert!(encoded["stages"][0].get("review_rounds").is_none());
}
