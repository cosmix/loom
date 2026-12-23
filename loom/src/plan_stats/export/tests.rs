use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration as StdDuration;

use chrono::{Duration, TimeZone, Utc};
use serde_json::Value;
use tempfile::TempDir;

use super::types::{Ceilings, LoomVersion, OsFamily};
use super::{build_export, export_from, summary_lines, ExportArchive, Exporter};
use crate::plan_stats::{
    archive_path, publish, scan_archive, GateCriterion, GateStats, ModelStats, PlanStatsRecord,
    StageStats, MAX_RECORD_BYTES, SCHEMA_VERSION,
};
use crate::tokens::TokenUsage;

fn exporter() -> Exporter {
    Exporter {
        loom_version: LoomVersion {
            major: 1,
            minor: 2,
            patch: 3,
            development: false,
        },
        os: OsFamily::Linux,
        ceilings: Ceilings { check_commands: 4 },
    }
}

fn record(id: &str, wall_secs: i64) -> PlanStatsRecord {
    let start = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
    PlanStatsRecord {
        schema_version: SCHEMA_VERSION,
        plan_id: id.to_owned(),
        plan_name: format!("SNTL-{id}-name cargo test /work/sntl/path"),
        project: Some(format!("SNTL-{id}-project")),
        started_at: start,
        ended_at: start + Duration::seconds(wall_secs),
        wall_secs,
        execution_secs: 30,
        totals: TokenUsage::default(),
        stages: vec![stage(id, 1, None), stage(id, 2, Some(2))],
        models: vec![ModelStats {
            model: format!("SNTL-{id}-model-sonnet"),
            lane: "claude".to_owned(),
            effort: Some(format!("SNTL-{id}-worker-effort")),
            agents: 1,
            tokens: TokenUsage::default(),
        }],
        languages: Some(vec![
            "SNTL-language-/work/sntl".to_owned(),
            "rust".to_owned(),
        ]),
        working: None,
        waits: None,
        native_children_unreported: None,
    }
}

fn stage(id: &str, index: u32, review_rounds: Option<u32>) -> StageStats {
    StageStats {
        id: format!("SNTL-{id}-stage-{index}-id"),
        name: format!("SNTL-{id}-stage-{index}-name"),
        stage_type: "standard".to_owned(),
        status: "completed".to_owned(),
        started_at: None,
        completed_at: None,
        execution_secs: 15,
        model: Some(format!("SNTL-{id}-stage-{index}-model")),
        effort: Some(format!("SNTL-{id}-stage-{index}-effort")),
        phases: Vec::new(),
        tokens: TokenUsage::default(),
        review_rounds,
        gates: Some(gates()),
    }
}

fn gates() -> GateStats {
    GateStats {
        runs: 2,
        failed: 0,
        wall_secs: 10,
        runs_first: 2,
        runs_continued: 0,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 7,
        criteria_run: 7,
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
    }
}

fn planted_archive() -> TempDir {
    let home = TempDir::new().unwrap();
    let mut first = record("SNTL-plan-one", 60);
    first.stages[0]
        .gates
        .as_mut()
        .unwrap()
        .slowest
        .push(GateCriterion {
            label: "acceptance-9137".to_owned(),
            secs: 9,
            runs: 1,
        });
    let mut second = record("SNTL-plan-two", 120);
    second.languages.as_mut().unwrap()[0] = "SNTL-language-two-/work/sntl".to_owned();
    publish(&first, home.path()).unwrap();
    publish(&second, home.path()).unwrap();
    home
}

fn export(home: &Path) -> (ExportArchive, String) {
    let out = home.join("export.json");
    let archive = export_from(home, &out, exporter()).unwrap();
    (archive, fs::read_to_string(out).unwrap())
}

fn read_export(home: &Path) -> (ExportArchive, Value) {
    let (archive, text) = export(home);
    (archive, serde_json::from_str(&text).unwrap())
}

#[test]
fn no_sentinel_string_reaches_the_export_bytes() {
    let home = planted_archive();
    let (archive, text) = export(home.path());
    assert_eq!(archive.plans, 2);
    assert_eq!(archive.skipped, 0);
    for sentinel in ["SNTL-", "acceptance-9137", "cargo test", "/work/sntl"] {
        assert!(!text.contains(sentinel), "export contains {sentinel}");
    }
    let file: Value = serde_json::from_str(&text).unwrap();
    for plan in file["plans"].as_array().unwrap() {
        assert_eq!(plan["workers"][0]["tier"], "sonnet");
        assert_eq!(plan["workers"][0]["lane"], "claude");
        assert_eq!(plan["languages"], serde_json::json!(["rust", "other"]));
        assert!(plan["stages"][0].get("review_rounds").is_none());
        assert_eq!(plan["stages"][1]["review_rounds"], 2);
    }
}

const LABELS: &[&str] = &[
    "linux",
    "macos",
    "freebsd",
    "other",
    "standard",
    "knowledge",
    "integration-verify",
    "knowledge-distill",
    "waiting-for-deps",
    "queued",
    "executing",
    "waiting-for-input",
    "blocked",
    "completed",
    "needs-handoff",
    "skipped",
    "merge-conflict",
    "completed-with-failures",
    "merge-blocked",
    "needs-human-review",
    "needs-adjudication",
    "claude",
    "codex",
    "agy",
    "haiku",
    "sonnet",
    "opus",
    "fable",
    "luna",
    "terra",
    "sol",
    "astra",
    "helium",
    "neon",
    "carbon",
    "rust",
    "typescript",
    "javascript",
    "python",
    "golang",
    "java",
    "kotlin",
    "scala",
    "csharp",
    "ruby",
    "php",
    "swift",
    "elixir",
    "cpp",
    "dart",
];

const FIELDS: &[&str] = &[
    "format_version",
    "exporter",
    "archive",
    "plans",
    "loom_version",
    "os",
    "ceilings",
    "major",
    "minor",
    "patch",
    "development",
    "check_commands",
    "skipped",
    "truncated",
    "wall_secs",
    "execution_secs",
    "stage_counts",
    "stages",
    "workers",
    "languages",
    "standard",
    "knowledge",
    "integration_verify",
    "knowledge_distill",
    "other",
    "stage_type",
    "status",
    "phase_secs",
    "review_rounds",
    "gates",
    "contract",
    "executing",
    "adjudication",
    "retry",
    "waiting",
    "lane",
    "tier",
    "agents",
    "runs",
    "failed",
    "criteria_run",
    "criteria_cached",
    "classes",
    "runs_first",
    "runs_continued",
    "runs_confirming",
    "runs_forced",
    "runs_answered",
    "wait_secs",
    "criteria_held",
    "criteria_answered",
    "held_pass_secs",
    "reruns_by_name",
    "tests_by_name",
    "reruns_whole",
    "reruns_unproven",
    "waits",
    "native_children_unreported",
    "claude",
    "codex",
    "agy",
    "behind_limit",
    "behind_ceiling",
    "shifted_leading",
    "shifted_no_room",
    "shifted_unavailable",
    "secs",
    "count",
];

fn assert_closed_values(value: &Value) {
    match value {
        Value::Object(object) => {
            for (name, value) in object {
                assert!(FIELDS.contains(&name.as_str()), "unknown field {name}");
                assert_closed_values(value);
            }
        }
        Value::Array(values) => values.iter().for_each(assert_closed_values),
        Value::String(label) => {
            assert!(LABELS.contains(&label.as_str()), "unknown label {label}");
        }
        Value::Number(number) => assert!(number.is_u64(), "expected unsigned integer: {number}"),
        Value::Bool(_) => {}
        Value::Null => panic!("unexpected null in the export"),
    }
}

#[test]
fn every_string_in_the_written_file_is_a_closed_set_member() {
    let home = planted_archive();
    let (archive, file) = read_export(home.path());
    assert_eq!(archive.plans, 2);
    assert_eq!(file["format_version"], 1);
    assert_closed_values(&file);
}

#[test]
fn plans_are_ordered_by_content_not_by_date() {
    let home = TempDir::new().unwrap();
    for (id, wall_secs) in [
        ("20261201T000000Z-first", 60),
        ("20261202T000000Z-second", 120),
        ("20261203T000000Z-third", 180),
    ] {
        let mut plan = record(id, wall_secs);
        for stage in &mut plan.stages {
            stage.stage_type = "knowledge".to_owned();
        }
        publish(&plan, home.path()).unwrap();
    }
    let mut fewer_stages = record("20261204T000000Z-one-stage", 60);
    fewer_stages.stages.truncate(1);
    fewer_stages.languages = Some(vec!["rust".to_owned()]);
    publish(&fewer_stages, home.path()).unwrap();
    let mut slower = record("20261205T000000Z-slower", 60);
    slower.execution_secs = 100;
    slower.stages.clear();
    publish(&slower, home.path()).unwrap();
    let mut alphabetically_first = record("20261130T000000Z-python", 60);
    for stage in &mut alphabetically_first.stages {
        stage.stage_type = "knowledge".to_owned();
    }
    alphabetically_first.languages = Some(vec!["python".to_owned()]);
    publish(&alphabetically_first, home.path()).unwrap();

    let (_, file) = read_export(home.path());
    let plans = file["plans"].as_array().unwrap();
    let wall_secs: Vec<_> = plans
        .iter()
        .map(|plan| plan["wall_secs"].as_u64().unwrap())
        .collect();
    assert_eq!(wall_secs, [60, 60, 60, 60, 120, 180]);
    assert_eq!(plans[0]["stages"].as_array().unwrap().len(), 1);
    assert_eq!(plans[1]["languages"], serde_json::json!(["python"]));
    assert_eq!(plans[2]["languages"], serde_json::json!(["rust", "other"]));
    assert_eq!(plans[3]["execution_secs"], 100);
}

#[test]
fn a_record_without_the_optional_fields_still_exports() {
    let home = TempDir::new().unwrap();
    let mut old = record("before-optional-fields", 60);
    old.languages = None;
    old.stages.truncate(1);
    let stored = serde_json::to_value(&old).unwrap();
    assert!(stored.get("languages").is_none());
    assert!(stored["stages"][0].get("review_rounds").is_none());
    publish(&old, home.path()).unwrap();

    let (archive, file) = read_export(home.path());
    assert_eq!(archive.plans, 1);
    assert!(file["plans"][0].get("languages").is_none());
    assert!(file["plans"][0]["stages"][0].get("review_rounds").is_none());
}

#[test]
fn the_export_of_one_archive_is_byte_identical_twice() {
    let home = planted_archive();
    let first = home.path().join("first.json");
    let second = home.path().join("second.json");
    export_from(home.path(), &first, exporter()).unwrap();
    export_from(home.path(), &second, exporter()).unwrap();
    assert_eq!(fs::read(first).unwrap(), fs::read(second).unwrap());
}

const BEFORE_RUN_CLASSES: &str = r#"{
    "schema_version": 1,
    "plan_id": "before-run-classes",
    "plan_name": "Archived plan",
    "started_at": "2026-10-02T08:00:00Z",
    "ended_at": "2026-10-02T08:01:00Z",
    "wall_secs": 60,
    "execution_secs": 30,
    "totals": { "input": 0, "cache_write": 0, "cache_read": 0, "output": 0 },
    "stages": [{
        "id": "check", "name": "Check", "stage_type": "standard", "status": "completed",
        "execution_secs": 30, "phases": [],
        "tokens": { "input": 0, "cache_write": 0, "cache_read": 0, "output": 0 },
        "gates": {
            "runs": 3, "failed": 1, "wall_secs": 25, "criteria_run": 7,
            "criteria_cached": 1, "criteria_kept": 3, "slowest": []
        }
    }],
    "models": [],
    "working": { "start": 1790928000, "bucket_secs": 30, "main": [1], "subagent": [0], "codex": [0] }
}"#;

fn write_archive_file(home: &Path, id: &str, bytes: impl AsRef<[u8]>) {
    let path = archive_path(home, id);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn an_archived_record_from_before_plan_1_is_exported_without_classes() {
    let home = TempDir::new().unwrap();
    write_archive_file(home.path(), "before-run-classes", BEFORE_RUN_CLASSES);
    let scan = scan_archive(home.path(), 1);
    assert_eq!(scan.records.len(), 1);
    let old = &scan.records[0];
    assert_eq!(old.schema_version, SCHEMA_VERSION);
    assert_eq!(old.working.as_ref().unwrap().agy, [0]);
    assert!(!old.stages[0].gates.as_ref().unwrap().has_run_classes());

    let (archive, file) = read_export(home.path());
    assert_eq!(archive.plans, 1);
    assert_eq!(archive.skipped, 0);
    let gates = &file["plans"][0]["stages"][0]["gates"];
    assert_eq!(gates["runs"], 3);
    assert_eq!(gates["criteria_run"], 7);
    assert!(gates.get("classes").is_none());

    let mut newer = record("with-run-classes", 120);
    newer.languages = None;
    newer.stages.truncate(1);
    newer.working = old.working.clone();
    publish(&newer, home.path()).unwrap();
    let out = home.path().join("both.json");
    let archive = export_from(home.path(), &out, exporter()).unwrap();
    assert_eq!(archive.plans, 2);
    assert_eq!(archive.skipped, 0);
    let file: Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
    let classes = &file["plans"][1]["stages"][0]["gates"]["classes"];
    assert_eq!(classes["runs_first"], 2);
    assert_eq!(classes["wait_secs"], 7);
}

#[test]
fn unreadable_oversize_and_unsupported_files_are_counted_as_skipped() {
    let home = TempDir::new().unwrap();
    publish(&record("current", 60), home.path()).unwrap();
    write_archive_file(home.path(), "corrupt", "{not json");
    write_archive_file(home.path(), "oversize", vec![b' '; MAX_RECORD_BYTES + 1]);
    let mut newer = record("future", 120);
    newer.schema_version = SCHEMA_VERSION + 1;
    write_archive_file(home.path(), "future", serde_json::to_vec(&newer).unwrap());

    let (archive, file) = read_export(home.path());
    assert_eq!(archive.plans, 1);
    assert_eq!(archive.skipped, 3);
    assert_eq!(file["archive"]["skipped"], 3);
    assert_eq!(file["plans"].as_array().unwrap().len(), 1);
}

#[test]
fn an_archive_over_the_limit_is_marked_truncated() {
    let home = TempDir::new().unwrap();
    for (id, wall_secs) in [("first", 60), ("second", 120), ("third", 180)] {
        publish(&record(id, wall_secs), home.path()).unwrap();
    }
    let export = build_export(home.path(), exporter(), 2);
    assert_eq!(export.archive.plans, 2);
    assert!(export.archive.truncated);
    assert_eq!(export.plans.len(), 2);
}

#[test]
fn a_missing_archive_exports_zero_plans() {
    let home = TempDir::new().unwrap();
    let (archive, file) = read_export(home.path());
    assert_eq!(
        archive,
        ExportArchive {
            plans: 0,
            skipped: 0,
            truncated: false
        }
    );
    assert_eq!(file["archive"]["plans"], 0);
    assert!(file["plans"].as_array().unwrap().is_empty());
}

#[test]
fn write_refuses_an_existing_file_and_leaves_it_alone() {
    let home = TempDir::new().unwrap();
    let out = home.path().join("export.json");
    fs::write(&out, b"keep").unwrap();
    let error = export_from(home.path(), &out, exporter()).unwrap_err();
    assert!(error.to_string().contains(&out.display().to_string()));
    assert!(error.to_string().contains("already exists"));
    assert_eq!(fs::read(&out).unwrap(), b"keep");
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
}

#[test]
fn write_refuses_a_dangling_symlink_at_the_name() {
    let home = TempDir::new().unwrap();
    let out = home.path().join("export.json");
    let target = home.path().join("missing.json");
    symlink(&target, &out).unwrap();
    let error = export_from(home.path(), &out, exporter()).unwrap_err();
    assert!(error.to_string().contains("already exists"));
    assert_eq!(fs::read_link(&out).unwrap(), target);
    assert!(!target.exists());
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
}

#[test]
fn write_creates_a_private_file_ending_in_a_newline() {
    let home = TempDir::new().unwrap();
    let (_, text) = export(home.path());
    let mode = fs::metadata(home.path().join("export.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(text.ends_with("}\n"));
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
}

#[test]
fn write_refuses_a_missing_parent_directory() {
    let home = TempDir::new().unwrap();
    let parent = home.path().join("missing");
    let out = parent.join("export.json");
    let error = export_from(home.path(), &out, exporter()).unwrap_err();
    assert!(error.to_string().contains(&out.display().to_string()));
    assert!(!parent.exists());
}

#[test]
fn write_refuses_a_fifo_parent_without_blocking() {
    let home = TempDir::new().unwrap();
    let parent = home.path().join("fifo");
    nix::unistd::mkfifo(&parent, nix::sys::stat::Mode::S_IRWXU).unwrap();
    let out = parent.join("export.json");
    let (sender, receiver) = mpsc::channel();
    let (home_path, out_path) = (home.path().to_path_buf(), out.clone());
    // On its own thread: an open that blocks must fail the test, not hang it.
    thread::spawn(move || {
        let result = export_from(&home_path, &out_path, exporter());
        let _ = sender.send(result.map(|_| ()).map_err(|error| error.to_string()));
    });
    let error = receiver
        .recv_timeout(StdDuration::from_secs(10))
        .expect("the export blocked on a FIFO parent")
        .unwrap_err();
    assert!(error.contains(&out.display().to_string()), "{error}");
}

#[test]
fn write_refuses_a_path_without_a_file_name() {
    let home = TempDir::new().unwrap();
    for out in [Path::new("/"), Path::new("..")] {
        let error = export_from(home.path(), out, exporter()).unwrap_err();
        assert!(error.to_string().contains("has no file name"));
    }
}

#[test]
fn the_summary_reports_counts_and_that_nothing_is_sent() {
    let out = Path::new("export.json");
    let mut archive = ExportArchive {
        plans: 1,
        skipped: 0,
        truncated: false,
    };
    let lines = summary_lines(&archive, out);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "Wrote 1 plan to export.json");
    assert!(lines[1].contains("fixed lists"));
    assert!(lines[1].contains("sends nothing"));

    archive.plans = 2;
    archive.skipped = 1;
    let lines = summary_lines(&archive, out);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "Wrote 2 plans to export.json");
    assert_eq!(lines[1], "Skipped 1 archive file this build cannot read");

    archive.truncated = true;
    let lines = summary_lines(&archive, out);
    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[2],
        "Read only the newest 1000 plans; older ones are not in the file"
    );
    assert!(lines[3].contains("sends nothing"));

    archive.skipped = 0;
    assert_eq!(summary_lines(&archive, out).len(), 3);
}

#[test]
fn write_refuses_a_path_that_ends_in_a_separator() {
    let home = TempDir::new().unwrap();
    for suffix in ["export.json/", "export.json/."] {
        let out = home.path().join(suffix);
        let error = export_from(home.path(), &out, exporter()).unwrap_err();
        assert!(error.to_string().contains("path separator"), "{error}");
    }
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}
