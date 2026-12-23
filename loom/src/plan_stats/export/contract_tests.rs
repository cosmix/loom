//! Frozen contracts for the statistics export: which strings may reach the file, what an
//! unrecorded field looks like, what is counted as skipped, and that no entry is replaced.
//!
//! Every archive here is written as files below a temporary loom home, so each record goes
//! through the archive reader (`scan_archive`) the command uses.

use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, TimeZone, Utc};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::export_from;
use super::types::{Ceilings, ExportArchive, Exporter, LoomVersion, OsFamily};
use crate::plan_stats::{
    scan_archive, GateCriterion, GateStats, ModelStats, PlanStatsRecord, StageStats, WorkingStats,
    SCHEMA_VERSION,
};
use crate::tokens::TokenUsage;

const MARK: &str = "SENTINEL";

/// The strings a record must keep for the archive reader to return it, by JSON path: the
/// times, a stage's type and status, and a model row's lane.
const KEPT: [&str; 7] = [
    "/ended_at",
    "/models/0/lane",
    "/stages/0/completed_at",
    "/stages/0/stage_type",
    "/stages/0/started_at",
    "/stages/0/status",
    "/started_at",
];

/// Strings that must be among the planted ones, or the walk covers less than it claims.
const PLANTED: [&str; 11] = [
    "/plan_id",
    "/plan_name",
    "/project",
    "/stages/0/id",
    "/stages/0/name",
    "/stages/0/model",
    "/stages/0/effort",
    "/stages/0/gates/slowest/0/label",
    "/models/0/model",
    "/models/0/effort",
    "/languages/0",
];

const OS_FAMILIES: &[&str] = &["linux", "macos", "freebsd", "other"];
const STAGE_TYPES: &[&str] = &[
    "standard",
    "knowledge",
    "integration-verify",
    "knowledge-distill",
    "other",
];
const STAGE_STATUSES: &[&str] = &[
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
    "other",
];
const LANES: &[&str] = &["claude", "codex", "agy", "other"];
const TIERS: &[&str] = &[
    "haiku", "sonnet", "opus", "fable", "luna", "terra", "sol", "astra", "helium", "neon",
    "carbon", "other",
];
const LANGUAGES: &[&str] = &[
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
    "other",
];

/// A record as JSON text, the way an older binary left it in the archive.
const ARCHIVED_TEXT: &str = r#"{
  "schema_version": @VERSION@,
  "plan_id": "@PLAN_ID@",
  "plan_name": "Archived plan",
  "started_at": "2026-10-02T08:00:00Z",
  "ended_at": "2026-10-02T08:10:00Z",
  "wall_secs": @WALL_SECS@,
  "execution_secs": 60,
  "totals": { "input": 1, "cache_write": 2, "cache_read": 3, "output": 4 },
  "stages": [
    {
      "id": "alpha",
      "name": "Alpha",
      "stage_type": "standard",
      "status": "completed",
      "started_at": "2026-10-02T08:00:00Z",
      "completed_at": "2026-10-02T08:10:00Z",
      "execution_secs": 60,
      "model": null,
      "effort": null,
      "phases": [],
      "tokens": { "input": 1, "cache_write": 2, "cache_read": 3, "output": 4 },
      "gates": @GATES@
    }
  ],
  "models": [],
  "working": @WORKING@
}"#;

/// Gate statistics from before the run classes: the retired key and none of the counters.
const GATES_WITHOUT_CLASSES: &str = r#"{
  "runs": 3, "failed": 1, "wall_secs": 40,
  "criteria_run": 7, "criteria_cached": 2, "criteria_kept": 3,
  "slowest": [{ "label": "acceptance-0", "secs": 9, "runs": 2 }]
}"#;

/// Gate statistics with the twelve run-class counters and no `reruns_unproven`.
const GATES_WITH_CLASSES: &str = r#"{
  "runs": 2, "failed": 0, "wall_secs": 40,
  "runs_first": 2, "runs_continued": 0, "runs_confirming": 0, "runs_forced": 0,
  "runs_answered": 0, "wait_secs": 7,
  "criteria_run": 7, "criteria_cached": 0, "criteria_held": 0, "criteria_answered": 0,
  "held_pass_secs": 0, "reruns_by_name": 0, "tests_by_name": 0, "reruns_whole": 0,
  "slowest": []
}"#;

const WORKING_WITHOUT_AGY: &str = r#"{
  "start": 1790928000, "bucket_secs": 30, "main": [1, 1], "subagent": [0, 2], "codex": [0, 1]
}"#;

const WORKING_WITH_AGY: &str = r#"{
  "start": 1790928000, "bucket_secs": 30,
  "main": [1, 1], "subagent": [0, 2], "codex": [0, 1], "agy": [0, 0]
}"#;

fn noon() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 21, 12, 0, 0).unwrap()
}

fn usage() -> TokenUsage {
    TokenUsage {
        input: 10,
        cache_write: 20,
        cache_read: 30,
        output: 40,
    }
}

fn gates() -> GateStats {
    GateStats {
        runs: 2,
        failed: 1,
        wall_secs: 50,
        runs_first: 1,
        runs_continued: 1,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 5,
        criteria_run: 6,
        criteria_cached: 0,
        criteria_held: 1,
        criteria_answered: 0,
        held_pass_secs: 0,
        reruns_by_name: 1,
        tests_by_name: 2,
        reruns_whole: 0,
        reruns_unproven: Some(1),
        slowest: vec![GateCriterion {
            label: "acceptance-1".to_string(),
            secs: 30,
            runs: 2,
        }],
        retired_kept: None,
    }
}

fn stage(start: DateTime<Utc>) -> StageStats {
    StageStats {
        id: "alpha".to_string(),
        name: "Alpha".to_string(),
        stage_type: "standard".to_string(),
        status: "completed".to_string(),
        started_at: Some(start + Duration::seconds(11)),
        completed_at: Some(start + Duration::seconds(311)),
        execution_secs: 240,
        model: Some("opus".to_string()),
        effort: Some("high".to_string()),
        // A span's phase name is a further string the reader insists on; the span is
        // added by `export_strings_are_closed_set_members` instead.
        phases: Vec::new(),
        tokens: usage(),
        review_rounds: Some(2),
        gates: Some(gates()),
    }
}

/// A record of the current version with every optional field present. Both literals name
/// every field, so a field added to the record has to be given a value here.
fn record(plan_id: &str, wall_secs: i64) -> Value {
    let start = noon() + Duration::seconds(wall_secs);
    let record = PlanStatsRecord {
        schema_version: SCHEMA_VERSION,
        plan_id: plan_id.to_string(),
        plan_name: "Demo plan".to_string(),
        project: Some("demo".to_string()),
        started_at: start,
        ended_at: start + Duration::seconds(wall_secs),
        wall_secs,
        execution_secs: 240,
        totals: usage(),
        stages: vec![stage(start)],
        models: vec![ModelStats {
            model: "opus".to_string(),
            effort: Some("high".to_string()),
            lane: "claude".to_string(),
            agents: 1,
            tokens: usage(),
        }],
        languages: Some(vec!["cobol".to_string()]),
        working: Some(WorkingStats {
            start: start.timestamp(),
            bucket_secs: 30,
            main: vec![1],
            subagent: vec![0],
            codex: vec![0],
            agy: vec![0],
        }),
        waits: None,
        native_children_unreported: None,
    };
    serde_json::to_value(record).unwrap()
}

/// `text` as the archive file of the run `plan_id`.
fn archive_file(home: &Path, plan_id: &str, text: &str) {
    let dir = home.join("stats").join("plans");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{plan_id}.json")), text).unwrap();
}

/// `record` in the file its plan id names.
fn archive(home: &Path, record: &Value) {
    let plan_id = record["plan_id"].as_str().unwrap();
    archive_file(home, plan_id, &record.to_string());
}

fn reader_returns(record: &Value) -> bool {
    let probe = TempDir::new().unwrap();
    archive(probe.path(), record);
    scan_archive(probe.path(), 10).records.len() == 1
}

/// Calls `visit` with the JSON path and text of every string value below `value`.
fn each_string(value: &Value, path: &str, visit: &mut dyn FnMut(&str, &str)) {
    match value {
        Value::String(text) => visit(path, text),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                each_string(item, &format!("{path}/{index}"), visit);
            }
        }
        Value::Object(fields) => {
            for (key, field) in fields {
                each_string(field, &format!("{path}/{key}"), visit);
            }
        }
        _ => {}
    }
}

/// A record whose strings are sentinels wherever the archive reader allows one.
struct Planted {
    record: Value,
    /// JSON paths that hold a sentinel, sorted.
    replaced: Vec<String>,
    /// JSON path and text of every string left alone, sorted by path.
    kept: Vec<(String, String)>,
}

/// Replaces every string of `record`, found by walking it, by `SENTINEL-<n>` counted up from
/// `first`, and puts a string back only when the reader refuses the record without it.
fn plant(mut record: Value, first: usize) -> Planted {
    assert!(reader_returns(&record), "the fixture itself is refused");
    let mut strings = Vec::new();
    each_string(&record, "", &mut |path, text| {
        strings.push((path.to_string(), text.to_string()));
    });
    strings.sort();
    let (mut replaced, mut kept) = (Vec::new(), Vec::new());
    for (index, (path, text)) in strings.into_iter().enumerate() {
        *record.pointer_mut(&path).unwrap() = json!(format!("{MARK}-{}", first + index));
        if reader_returns(&record) {
            replaced.push(path);
        } else {
            *record.pointer_mut(&path).unwrap() = json!(text);
            kept.push((path, text));
        }
    }
    Planted {
        record,
        replaced,
        kept,
    }
}

fn planted_pair() -> [Planted; 2] {
    [
        plant(record("20261121T120000Z-one", 600), 100),
        plant(record("20261121T120000Z-two", 900), 200),
    ]
}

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

/// What one export returned and wrote.
struct Exported {
    archive: ExportArchive,
    text: String,
    file: Value,
}

impl Exported {
    /// The one plan of the file with this wall time; the file holds no other identity.
    fn plan(&self, wall_secs: u64) -> &Value {
        let plans = self.file["plans"].as_array().unwrap();
        let mut found = plans.iter().filter(|plan| plan["wall_secs"] == wall_secs);
        let plan = found.next().expect("the plan is in the file");
        assert!(found.next().is_none(), "the plan is in the file twice");
        plan
    }

    fn assert_counts(&self, plans: u64, skipped: u64) {
        assert_eq!((self.archive.plans, self.archive.skipped), (plans, skipped));
        assert_eq!(self.file["archive"]["plans"], plans);
        assert_eq!(self.file["archive"]["skipped"], skipped);
        assert_eq!(
            self.file["plans"].as_array().unwrap().len() as u64,
            plans,
            "the count and the list of plans differ"
        );
    }
}

fn export(home: &Path) -> Exported {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("export.json");
    let archive = export_from(home, &out, exporter()).expect("export");
    let text = fs::read_to_string(&out).unwrap();
    let file = serde_json::from_str(&text).unwrap();
    Exported {
        archive,
        text,
        file,
    }
}

fn has_key(object: &Value, key: &str) -> bool {
    object.as_object().unwrap().contains_key(key)
}

#[test]
fn export_holds_no_record_string() {
    let home = TempDir::new().unwrap();
    let planted = planted_pair();
    for plan in &planted {
        let kept: Vec<&str> = plan.kept.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(kept, KEPT, "strings the reader does not let go of");
        for path in PLANTED {
            assert!(
                plan.replaced.iter().any(|p| p == path),
                "{path} not planted"
            );
        }
        archive(home.path(), &plan.record);
    }

    let exported = export(home.path());

    exported.assert_counts(2, 0);
    assert_eq!(exported.file["format_version"], 1);
    let text = &exported.text;
    assert!(!text.contains(MARK), "a record string left:\n{text}");
    let times = planted
        .iter()
        .flat_map(|plan| &plan.kept)
        .filter(|(path, _)| path.ends_with("_at"));
    for (path, time) in times {
        assert!(!text.contains(time.as_str()), "{path} left as {time}");
        let epoch = time.parse::<DateTime<Utc>>().unwrap().timestamp();
        assert!(!text.contains(&epoch.to_string()), "{path} left as {epoch}");
    }
    for wall_secs in [600, 900] {
        assert_eq!(exported.plan(wall_secs)["languages"], json!(["other"]));
    }
}

/// The first planted record plus what the walk cannot plant: a model row that names a known
/// tier inside a private name, a genuine gate label (the reader drops any other), a phase
/// span, and two unknown languages beside a known one.
fn closed_set_record(planted: &Planted) -> Value {
    let mut record = planted.record.clone();
    let mut row = record["models"][0].clone();
    row["model"] = json!("SENTINEL-model-sonnet");
    row["agents"] = json!(3);
    record["models"].as_array_mut().unwrap().push(row);
    record["stages"][0]["gates"]["slowest"][0]["label"] = json!("acceptance-9137");
    record["stages"][0]["phases"] = json!([{
        "phase": "executing",
        "started_at": "2026-11-21T12:34:56Z",
        "ended_at": "2026-11-21T12:35:56Z",
    }]);
    record["languages"] = json!(["SENTINEL-lang-a", "rust", "SENTINEL-lang-b"]);
    record
}

#[test]
fn export_strings_are_closed_set_members() {
    let home = TempDir::new().unwrap();
    let [first, second] = planted_pair();
    archive(home.path(), &closed_set_record(&first));
    archive(home.path(), &second.record);

    let exported = export(home.path());

    exported.assert_counts(2, 0);
    assert!(!exported.text.contains(MARK), "{}", exported.text);
    let members = [
        OS_FAMILIES,
        STAGE_TYPES,
        STAGE_STATUSES,
        LANES,
        TIERS,
        LANGUAGES,
    ]
    .concat();
    each_string(&exported.file, "", &mut |path, text| {
        assert!(members.contains(&text), "{path} holds {text:?}");
    });
    let plan = exported.plan(600);
    assert_eq!(plan["stages"][0]["stage_type"], "standard");
    assert_eq!(plan["stages"][0]["status"], "completed");
    let workers = plan["workers"].as_array().unwrap();
    assert_eq!(workers.len(), 2, "{workers:?}");
    for (tier, agents) in [("sonnet", 3), ("other", 1)] {
        let worker = json!({ "lane": "claude", "tier": tier, "agents": agents });
        assert!(workers.contains(&worker), "no {worker} in {workers:?}");
    }
    let languages = plan["languages"].as_array().unwrap();
    assert_eq!(languages.len(), 2, "`other` once: {languages:?}");
    assert!(languages.contains(&json!("other")) && languages.contains(&json!("rust")));
}

fn assert_refuses(home: &Path, out: &Path) {
    let error = export_from(home, out, exporter()).expect_err("an existing entry was replaced");
    let message = format!("{error:#}");
    assert!(
        message.contains(&out.display().to_string()),
        "the error does not name {}: {message}",
        out.display()
    );
}

#[test]
fn export_never_overwrites() {
    let home = TempDir::new().unwrap();
    archive(home.path(), &record("20261121T120000Z-one", 600));
    let dir = TempDir::new().unwrap();

    let file = dir.path().join("existing.json");
    fs::write(&file, "keep").unwrap();
    assert_refuses(home.path(), &file);
    assert_eq!(fs::read(&file).unwrap(), b"keep");

    let target = dir.path().join("target.json");
    let link = dir.path().join("link.json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_refuses(home.path(), &link);
    assert!(!target.exists(), "the export wrote through the link");
    assert_eq!(
        fs::read_link(&link).unwrap(),
        target,
        "the link was replaced"
    );

    // The same archive and directory accept a new name, so the refusals are about the entry.
    let fresh = dir.path().join("fresh.json");
    export_from(home.path(), &fresh, exporter()).expect("a new name is written");
    assert!(fresh.is_file());
}

#[test]
fn export_counts_what_it_cannot_read() {
    let home = TempDir::new().unwrap();
    archive(home.path(), &record("20261121T120000Z-current", 600));
    let mut foreign = record("20261121T120000Z-foreign", 900);
    foreign["schema_version"] = json!(SCHEMA_VERSION + 1);
    archive(home.path(), &foreign);
    archive_file(home.path(), "20261121T120000Z-corrupt", "{not json");

    let exported = export(home.path());

    exported.assert_counts(1, 2);
    assert_eq!(exported.plan(600)["execution_secs"], 240);
}

fn archived_text(
    version: u32,
    plan_id: &str,
    wall_secs: u64,
    gates: &str,
    working: &str,
) -> String {
    ARCHIVED_TEXT
        .replace("@VERSION@", &version.to_string())
        .replace("@PLAN_ID@", plan_id)
        .replace("@WALL_SECS@", &wall_secs.to_string())
        .replace("@GATES@", gates)
        .replace("@WORKING@", working)
}

/// Four records told apart by wall time: 100 without the optional fields, 200 with both at
/// their empty values, 300 of schema version 1, 400 with run classes.
fn archive_records_of_every_age(home: &Path) {
    let mut unrecorded = record("20261121T120000Z-unrecorded", 100);
    unrecorded.as_object_mut().unwrap().remove("languages");
    let stage = unrecorded["stages"][0].as_object_mut().unwrap();
    stage.remove("review_rounds");
    archive(home, &unrecorded);

    let mut empty = record("20261121T120000Z-empty", 200);
    empty["languages"] = json!([]);
    empty["stages"][0]["review_rounds"] = json!(0);
    archive(home, &empty);

    let oldest = "20261002T080000Z-oldest";
    let text = archived_text(1, oldest, 300, GATES_WITHOUT_CLASSES, WORKING_WITHOUT_AGY);
    archive_file(home, oldest, &text);
    let classed = "20261002T080000Z-classed";
    let text = archived_text(2, classed, 400, GATES_WITH_CLASSES, WORKING_WITH_AGY);
    archive_file(home, classed, &text);
}

#[test]
fn export_leaves_unrecorded_fields_absent() {
    let home = TempDir::new().unwrap();
    archive_records_of_every_age(home.path());

    let exported = export(home.path());

    exported.assert_counts(4, 0);
    for wall_secs in [100, 300, 400] {
        let plan = exported.plan(wall_secs);
        assert!(!has_key(plan, "languages"), "{plan}");
        assert!(!has_key(&plan["stages"][0], "review_rounds"), "{plan}");
    }
    let empty = exported.plan(200);
    assert_eq!(empty["languages"], json!([]));
    assert_eq!(empty["stages"][0]["review_rounds"], 0);

    let unclassed = &exported.plan(300)["stages"][0]["gates"];
    assert_eq!(unclassed["runs"], 3);
    assert_eq!(unclassed["criteria_run"], 7);
    for key in ["classes", "runs_first", "wait_secs", "criteria_held"] {
        assert!(
            !has_key(unclassed, key),
            "{key} was never recorded: {unclassed}"
        );
    }
    let classes = &exported.plan(400)["stages"][0]["gates"]["classes"];
    assert_eq!(classes["runs_first"], 2);
    assert_eq!(classes["wait_secs"], 7);
    assert!(!has_key(classes, "reruns_unproven"), "{classes}");
}

fn waits_fixture_json() -> Value {
    json!({
        "stages": { "secs": 90, "count": 2 },
        "claude": {
            "behind_limit": { "secs": 0, "count": 0 },
            "behind_ceiling": { "secs": 0, "count": 0 },
            "shifted_leading": 5,
            "shifted_no_room": 1,
            "shifted_unavailable": 0
        },
        "codex": {
            "behind_limit": { "secs": 40, "count": 2 },
            "behind_ceiling": { "secs": 5, "count": 1 },
            "shifted_leading": 0,
            "shifted_no_room": 0,
            "shifted_unavailable": 0
        },
        "agy": {
            "behind_limit": { "secs": 0, "count": 0 },
            "behind_ceiling": { "secs": 0, "count": 0 },
            "shifted_leading": 0,
            "shifted_no_room": 0,
            "shifted_unavailable": 0
        }
    })
}

#[test]
fn the_export_keeps_the_wait_numbers_and_refuses_a_planted_string() {
    let home = TempDir::new().unwrap();
    let mut with_waits = record("20261121T120000Z-waits", 600);
    with_waits["waits"] = waits_fixture_json();
    with_waits["native_children_unreported"] = json!(3);
    archive(home.path(), &with_waits);

    let exported = export(home.path());
    exported.assert_counts(1, 0);
    let plan = exported.plan(600);
    assert_eq!(plan["waits"], waits_fixture_json());
    assert_eq!(plan["native_children_unreported"], 3);

    for pointer in [
        "/waits/stages/secs",
        "/waits/claude/behind_limit/count",
        "/waits/codex/behind_ceiling/secs",
        "/waits/agy/shifted_leading",
        "/waits/claude/shifted_no_room",
        "/waits/codex/shifted_unavailable",
        "/native_children_unreported",
    ] {
        let mut planted = with_waits.clone();
        *planted.pointer_mut(pointer).unwrap() = json!(MARK);
        let probe = TempDir::new().unwrap();
        archive(probe.path(), &planted);
        let result = export(probe.path());
        result.assert_counts(0, 1);
        assert!(!result.text.contains(MARK), "{pointer} reached export");
    }
}
