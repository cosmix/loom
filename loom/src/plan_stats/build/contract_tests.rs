//! Frozen contracts for what plan finish writes into the record beyond the
//! stage timings: the well-formed review rounds of each stage, counted from
//! `reviews/<stage>/` (a store that cannot be read leaves the count out), and
//! the languages detected from the project's marker files (the archive never
//! carries the text of those files).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;

use crate::models::stage::Stage;
use crate::plan_stats::tests_fixture::{at, finished, work_dir as make_work_dir, PLAN_TABLE};
use crate::plan_stats::{finish_plan, read_current, PlanStatsRecord, Published, SCHEMA_VERSION};
use crate::user_config::redirect_user_config;
use crate::verify::review::store::{write_round, ReviewRound, RECORD_VERSION};

const CARGO_TOML: &str = "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const GO_MOD: &str = "module example.com/fixture\n\ngo 1.22\n";
const DOCKERFILE: &str = "FROM scratch\nCMD [\"private-command\"]\n";

fn plan_stages() -> Vec<Stage> {
    vec![
        finished("alpha", 0, 100, 80),
        finished("beta", 100, 200, 90),
    ]
}

fn plan_work_dir(root: &Path) -> PathBuf {
    make_work_dir(root, PLAN_TABLE, &plan_stages())
}

fn review_round(number: u32, scope: Option<Vec<String>>, malformed: Option<String>) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: "reviewer".to_string(),
        harvested_at: at(i64::from(number)),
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

/// A well-formed round that reviewed the whole change.
fn unscoped(number: u32) -> ReviewRound {
    review_round(number, None, None)
}

/// A well-formed round that reviewed only `src/a.txt`; it never satisfies the gate.
fn scoped(number: u32) -> ReviewRound {
    review_round(number, Some(vec!["src/a.txt".to_string()]), None)
}

/// A round whose review block could not be read; it records no findings.
fn malformed(number: u32) -> ReviewRound {
    review_round(number, None, Some("no loom-review block".to_string()))
}

fn record_rounds(work_dir: &Path, stage: &str, rounds: &[ReviewRound]) {
    for round in rounds {
        write_round(work_dir, stage, round).expect("record the review round");
    }
}

fn review_rounds_of(record: &PlanStatsRecord, id: &str) -> Option<u32> {
    record
        .stages
        .iter()
        .find(|stage| stage.id == id)
        .unwrap_or_else(|| panic!("no stage '{id}' in the record"))
        .review_rounds
}

fn archived_stage<'a>(archive: &'a Value, id: &str) -> &'a Value {
    archive["stages"]
        .as_array()
        .expect("the archive lists its stages")
        .iter()
        .find(|stage| stage["id"] == id)
        .unwrap_or_else(|| panic!("no stage '{id}' in the archive"))
}

fn json_file(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn write_project(root: &Path, files: &[(&str, &str)]) {
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for (name, content) in files {
        std::fs::write(root.join(name), content).unwrap();
    }
}

/// Finishes the plan of a project holding `files` under a home of its own;
/// returns the current copy and the archive's text.
fn finish_project(files: &[(&str, &str)]) -> (PlanStatsRecord, String) {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    write_project(root.path(), files);
    let work_dir = plan_work_dir(root.path());
    let Published::Written(archive) = finish_plan(&work_dir).expect("finish") else {
        panic!("the first finish of a run must write its archive");
    };
    let text = std::fs::read_to_string(&archive).expect("read the archive");
    let current = read_current(&work_dir).expect("finish exposes the current copy");
    (current, text)
}

#[test]
fn review_rounds_written_at_plan_finish() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = plan_work_dir(root.path());
    record_rounds(&work_dir, "alpha", &[unscoped(1), scoped(2), malformed(3)]);

    finish_plan(&work_dir).expect("finish");
    let record = read_current(&work_dir).expect("finish exposes the current copy");

    assert_eq!(
        review_rounds_of(&record, "alpha"),
        Some(2),
        "alpha counts its well-formed rounds, scoped ones included; malformed and other-stage rounds do not count"
    );
    assert_eq!(
        review_rounds_of(&record, "beta"),
        Some(0),
        "a stage with no review store is a recorded zero"
    );
    assert_eq!(
        record.schema_version, SCHEMA_VERSION,
        "the record carries the current schema version"
    );
    assert_eq!(
        SCHEMA_VERSION, 2,
        "the review-round field bumped the schema"
    );
}

#[test]
fn review_rounds_store_failure_does_not_fail_finish() {
    let home = TempDir::new().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let root = TempDir::new().unwrap();
    let work_dir = plan_work_dir(root.path());
    let alpha_reviews = work_dir.join("reviews").join("alpha");
    std::fs::create_dir_all(&alpha_reviews).unwrap();
    std::fs::write(alpha_reviews.join("round-1.json"), "not-json").unwrap();

    let Published::Written(archive) = finish_plan(&work_dir).expect("finish must succeed") else {
        panic!("the first finish of a run must write its archive");
    };
    let record = read_current(&work_dir).expect("finish exposes the current copy");

    assert_eq!(
        review_rounds_of(&record, "alpha"),
        None,
        "an unreadable review store leaves the stage unrecorded"
    );
    assert_eq!(
        review_rounds_of(&record, "beta"),
        Some(0),
        "an unrelated stage keeps its count when another store fails"
    );
    let archived = json_file(&archive);
    assert!(
        archived_stage(&archived, "alpha")
            .get("review_rounds")
            .is_none(),
        "the archive writes an unrecorded count as an absent key"
    );
    assert_eq!(
        archived_stage(&archived, "beta")["review_rounds"],
        0,
        "the archive carries beta's recorded zero"
    );
}

#[test]
fn languages_written_at_plan_finish() {
    let (current, archive) = finish_project(&[
        ("Cargo.toml", CARGO_TOML),
        ("go.mod", GO_MOD),
        ("Dockerfile", DOCKERFILE),
    ]);
    assert_eq!(
        current.languages,
        Some(vec!["golang".to_string(), "rust".to_string()]),
        "languages are sorted, one per detected kind; a Dockerfile is no language"
    );
    assert!(
        !archive.contains("private-command"),
        "the archive carries the text of a marker file"
    );

    let (empty, empty_archive) = finish_project(&[]);
    assert_eq!(
        empty.languages,
        Some(Vec::new()),
        "a project with no detected language records an empty list"
    );
    let archived: Value = serde_json::from_str(&empty_archive).expect("archive is JSON");
    assert_eq!(
        archived.get("languages"),
        Some(&Value::Array(Vec::new())),
        "the archive writes the empty list as an empty array"
    );
}
