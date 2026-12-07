//! Contract tests for the global statistics reader: each builds its own loom
//! home in a temporary directory and never reads the real user directory.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::{collect_global_stats, plan_record, GlobalStats};

/// 2026-11-03T10:00:00Z.
const T10: i64 = 1_793_700_000;
const HOUR: i64 = 3600;

fn iso(secs: i64) -> String {
    DateTime::from_timestamp(secs, 0)
        .expect("valid timestamp")
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn usage(input: u64, cache_write: u64, cache_read: u64, output: u64) -> Value {
    json!({ "input": input, "cache_write": cache_write, "cache_read": cache_read, "output": output })
}

fn span(phase: &str, start: i64, end: Option<i64>) -> Value {
    json!({ "phase": phase, "started_at": iso(start), "ended_at": end.map(iso) })
}

/// A schema-1 `PlanStatsRecord` with one stage holding `phases`.
fn record(plan_id: &str, started: i64, ended: i64, phases: Vec<Value>) -> Value {
    let tokens = usage(100, 200, 300, 50);
    json!({
        "schema_version": 1,
        "plan_id": plan_id,
        "plan_name": format!("Plan {plan_id}"),
        "started_at": iso(started),
        "ended_at": iso(ended),
        "wall_secs": ended - started,
        "execution_secs": ended - started,
        "totals": tokens,
        "stages": [{
            "id": "build",
            "name": "Build",
            "stage_type": "standard",
            "status": "completed",
            "started_at": iso(started),
            "completed_at": null,
            "execution_secs": ended - started,
            "model": "claude-sonnet-5-5",
            "effort": "high",
            "phases": phases,
            "tokens": tokens,
        }],
        "models": [{
            "model": "claude-sonnet-5-5",
            "effort": "high",
            "lane": "claude",
            "agents": 1,
            "tokens": tokens,
        }],
    })
}

fn simple_record(plan_id: &str) -> Value {
    record(
        plan_id,
        T10,
        T10 + HOUR,
        vec![span("executing", T10, Some(T10 + HOUR))],
    )
}

fn archive_dir(home: &Path) -> PathBuf {
    let dir = home.join("stats").join("plans");
    fs::create_dir_all(&dir).expect("create archive dir");
    dir
}

fn write_record(home: &Path, value: &Value) {
    let id = value["plan_id"].as_str().expect("plan id");
    let path = archive_dir(home).join(format!("{id}.json"));
    fs::write(path, serde_json::to_vec_pretty(value).expect("encode")).expect("write record");
}

#[test]
fn corrupt_record_is_counted_not_fatal() {
    let home = TempDir::new().expect("temp home");
    write_record(home.path(), &simple_record("20261103T100000Z-alpha-0001"));
    write_record(home.path(), &simple_record("20261104T100000Z-beta-0002"));
    let corrupt = archive_dir(home.path()).join("20261105T100000Z-gamma-0003.json");
    fs::write(corrupt, "{not json").expect("write corrupt record");

    let stats = collect_global_stats(home.path());

    let mut ids: Vec<&str> = stats.plans.iter().map(|p| p.plan_id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        ["20261103T100000Z-alpha-0001", "20261104T100000Z-beta-0002"]
    );
    assert_eq!(stats.skipped.unreadable, 1);
}

#[test]
fn symlinked_record_is_not_followed() {
    let home = TempDir::new().expect("temp home");
    let outside = TempDir::new().expect("outside dir");
    let outside_id = "20261104T100000Z-outside-0002";
    let target = outside.path().join(format!("{outside_id}.json"));
    let encoded = serde_json::to_vec(&simple_record(outside_id)).expect("encode");
    fs::write(&target, encoded).expect("write outside record");
    write_record(home.path(), &simple_record("20261103T100000Z-inside-0001"));
    let link = archive_dir(home.path()).join(format!("{outside_id}.json"));
    std::os::unix::fs::symlink(&target, link).expect("create symlink");

    let stats = collect_global_stats(home.path());

    let ids: Vec<&str> = stats.plans.iter().map(|p| p.plan_id.as_str()).collect();
    assert_eq!(ids, ["20261103T100000Z-inside-0001"]);
    assert_eq!(stats.skipped.unreadable, 1);
}

fn quota_row(observed_at: i64, used_percent: f64) -> String {
    let row = json!({
        "schema_version": 1,
        "observed_at": observed_at,
        "windows": [{
            "kind": "seven-day",
            "used_percent": used_percent,
            "resets_at": T10 + 7 * 24 * HOUR,
        }],
        "plan": "max",
    });
    format!("{row}\n")
}

fn write_history(home: &Path, project_dir: &str, rows: &[String]) {
    let dir = home
        .join("plan")
        .join(project_dir)
        .join("quota")
        .join("history");
    fs::create_dir_all(&dir).expect("create history dir");
    fs::write(dir.join("claude.jsonl"), rows.concat()).expect("write history");
}

#[test]
fn quota_readings_shared_by_two_projects_count_once() {
    let home = TempDir::new().expect("temp home");
    let shared = [
        quota_row(T10 + 60, 20.5),
        quota_row(T10 + 2 * HOUR + 60, 30.5),
    ];
    let mut alpha = shared.to_vec();
    alpha.push(quota_row(T10 + 4 * HOUR + 60, 40.5));
    let mut beta = shared.to_vec();
    beta.push(quota_row(T10 + 6 * HOUR + 60, 50.5));
    write_history(home.path(), "alpha-0123456789ab", &alpha);
    write_history(home.path(), "beta-ba9876543210", &beta);

    let stats = collect_global_stats(home.path());

    let claude: Vec<_> = stats
        .quota
        .iter()
        .filter(|series| series.provider == "claude")
        .collect();
    assert_eq!(claude.len(), 1, "one claude series");
    let points: Vec<(i64, f64)> = claude[0]
        .points
        .iter()
        .map(|point| (point.at, point.used_percent))
        .collect();
    assert_eq!(points.len(), 4, "shared readings count once: {points:?}");
    let percents: Vec<f64> = points.iter().map(|(_, used)| *used).collect();
    assert_eq!(percents, [20.5, 30.5, 40.5, 50.5]);
}

#[test]
fn open_phase_span_ends_at_the_plan_end() {
    let home = TempDir::new().expect("temp home");
    let ended = T10 + HOUR;
    let phases = vec![span("executing", ended - 600, None)];
    write_record(
        home.path(),
        &record("20261103T100000Z-open-0001", T10, ended, phases),
    );

    let stats = collect_global_stats(home.path());

    assert_eq!(stats.plans.len(), 1);
    let stage = &stats.plans[0].stages[0];
    assert_eq!(stage.phase_secs.executing, 600);
    let booked: i64 = stage.hours.iter().map(|(_, secs)| secs[1]).sum();
    assert_eq!(booked, 600);
}

#[test]
fn span_is_split_at_the_hour_boundary() {
    let home = TempDir::new().expect("temp home");
    let t11 = T10 + HOUR;
    let phases = vec![
        span("executing", T10 + 50 * 60, Some(t11 + 20 * 60)),
        span("adjudication", t11 + 20 * 60, Some(t11 + 30 * 60)),
    ];
    write_record(
        home.path(),
        &record("20261103T100000Z-split-0001", T10, t11 + 30 * 60, phases),
    );

    let stats = collect_global_stats(home.path());

    assert_eq!(stats.plans.len(), 1);
    let stage = &stats.plans[0].stages[0];
    assert_eq!(
        stage.hours,
        vec![(T10, [0, 600, 0, 0, 0]), (t11, [0, 1200, 600, 0, 0])]
    );
    assert_eq!(stage.phase_secs.executing, 1800);
    assert_eq!(stage.phase_secs.adjudication, 600);
}

#[test]
fn plan_id_that_only_sanitises_to_a_match_is_refused() {
    let home = TempDir::new().expect("temp home");
    write_record(home.path(), &simple_record("a-b"));

    let found = plan_record(home.path(), "a-b").expect("exact id is found");
    assert_eq!(found.plan_id, "a-b");
    for requested in ["a.b", "a/b", "../a-b", ""] {
        assert!(
            plan_record(home.path(), requested).is_none(),
            "{requested:?} must not resolve to the record a-b"
        );
    }
}

#[test]
fn wire_fixture_round_trips() {
    let text = include_str!("../../../web/src/api/fixtures/statistics.json");
    let fixture: Value = serde_json::from_str(text).expect("fixture is JSON");
    let stats: GlobalStats = serde_json::from_value(fixture.clone()).expect("fixture parses");
    assert_eq!(stats.plans.len(), 3);
    let back = serde_json::to_value(&stats).expect("encode");
    assert_eq!(back, fixture);
}
