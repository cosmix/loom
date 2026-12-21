//! Unit tests of the reader's rules, each over its own loom home in a temporary directory.

use std::fs;
use std::path::Path;

use chrono::{DateTime, SecondsFormat};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::{collect_global_stats, plan_record, MAX_PLANS};
use crate::plan_stats::{DISPLAYABLE_SECS, SCHEMA_VERSION};

/// 2026-11-03T10:00:00Z.
const T10: i64 = 1_793_700_000;
const HOUR: i64 = 3600;
/// 2026-11-04T00:00:00Z.
const MIDNIGHT: i64 = T10 + 14 * HOUR;

fn iso(secs: i64) -> String {
    DateTime::from_timestamp(secs, 0)
        .expect("valid timestamp")
        .to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn span(phase: &str, start: i64, end: i64) -> Value {
    json!({ "phase": phase, "started_at": iso(start), "ended_at": iso(end) })
}

fn record(plan_id: &str, ended: i64, phases: Vec<Value>) -> Value {
    let tokens = json!({ "input": 1, "cache_write": 2, "cache_read": 3, "output": 4 });
    json!({
        "schema_version": SCHEMA_VERSION,
        "plan_id": plan_id,
        "plan_name": "Plan",
        "project": "alpha",
        "started_at": iso(T10),
        "ended_at": iso(ended),
        "wall_secs": ended - T10,
        "execution_secs": 0,
        "totals": tokens,
        "stages": [{
            "id": "a", "name": "A", "stage_type": "standard", "status": "completed",
            "started_at": null, "completed_at": null, "execution_secs": 0,
            "model": null, "effort": null, "phases": phases, "tokens": tokens,
        }],
        "models": [],
    })
}

fn write_text(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
    fs::write(path, text).expect("write file");
}

fn write_record(home: &Path, name: &str, value: &Value) {
    write_text(
        &home.join("stats/plans").join(format!("{name}.json")),
        &value.to_string(),
    );
}

#[test]
fn spans_split_at_hours_and_midnight_and_phase_totals_are_their_sums() {
    let home = TempDir::new().unwrap();
    let phases = vec![
        span("contract", T10 + 50 * 60, T10 + HOUR + 20 * 60),
        span("waiting", MIDNIGHT - 60, MIDNIGHT + 120),
        span("retry", MIDNIGHT + 120, MIDNIGHT + 150),
    ];
    write_record(home.path(), "a", &record("a", MIDNIGHT + HOUR, phases));
    let stats = collect_global_stats(home.path());
    let stage = &stats.plans[0].stages[0];
    assert_eq!(
        stage.hours,
        vec![
            (T10, [600, 0, 0, 0, 0]),
            (T10 + HOUR, [1200, 0, 0, 0, 0]),
            (MIDNIGHT - HOUR, [0, 0, 0, 0, 60]),
            (MIDNIGHT, [0, 0, 0, 30, 120]),
        ]
    );
    let secs = &stage.phase_secs;
    assert_eq!(
        [
            secs.contract,
            secs.executing,
            secs.adjudication,
            secs.retry,
            secs.waiting
        ],
        [1800, 0, 0, 30, 180]
    );
}

#[test]
fn a_stage_without_spans_gets_one_empty_entry_at_the_plan_end() {
    let home = TempDir::new().unwrap();
    write_record(home.path(), "a", &record("a", T10 + HOUR + 5, Vec::new()));
    let stats = collect_global_stats(home.path());
    assert_eq!(stats.plans[0].stages[0].hours, vec![(T10 + HOUR, [0; 5])]);
}

#[test]
fn plans_are_newest_first_by_end_and_refusals_are_classified() {
    let home = TempDir::new().unwrap();
    write_record(home.path(), "a", &record("a", T10 + 2 * HOUR, Vec::new()));
    write_record(home.path(), "b", &record("b", T10 + HOUR, Vec::new()));
    let mut future = record("c", T10, Vec::new());
    future["schema_version"] = json!(SCHEMA_VERSION + 1);
    future["added_later"] = json!(true);
    write_record(home.path(), "c", &future);
    let mut previous = record("g", T10, Vec::new());
    previous["schema_version"] = json!(0);
    write_record(home.path(), "g", &previous);
    let mut added = record("h", T10, Vec::new());
    added["added_now"] = json!(true);
    write_record(home.path(), "h", &added);
    let mut planted = record("d", T10, Vec::new());
    planted["stages"][0]["status"] = json!("not-a-status");
    write_record(home.path(), "d", &planted);
    write_text(
        &home.path().join("stats/plans/e.json"),
        &" ".repeat(1024 * 1024 + 1),
    );
    fs::create_dir(home.path().join("stats/plans/f.json")).unwrap();

    let stats = collect_global_stats(home.path());

    let ids: Vec<&str> = stats.plans.iter().map(|p| p.plan_id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(stats.plans[0].project.as_deref(), Some("alpha"));
    assert_eq!(
        stats.skipped.unsupported, 2,
        "a future version and one before the oldest readable"
    );
    assert_eq!(stats.skipped.oversize, 1);
    assert_eq!(
        stats.skipped.unreadable, 3,
        "bad status, directory, added key"
    );
    assert!(!stats.truncated);
}

#[test]
fn the_archive_is_cut_at_the_plan_limit_keeping_the_newest_names() {
    let home = TempDir::new().unwrap();
    for index in 0..=MAX_PLANS {
        let id = format!("p{index:05}");
        write_record(home.path(), &id, &record(&id, T10 + HOUR, Vec::new()));
    }
    let stats = collect_global_stats(home.path());
    assert_eq!(stats.plans.len(), MAX_PLANS);
    assert!(stats.truncated);
    assert!(stats.plans.iter().all(|plan| plan.plan_id != "p00000"));
}

fn quota_row(observed_at: i64, five: f64, seven: f64, resets_at: i64) -> String {
    let row = json!({
        "schema_version": 1,
        "observed_at": observed_at,
        "windows": [
            { "kind": "five-hour", "used_percent": five, "resets_at": resets_at },
            { "kind": "seven-day", "used_percent": seven, "resets_at": T10 + 100 * HOUR },
        ],
        "plan": if observed_at > T10 + HOUR { "newer" } else { "older" },
    });
    format!("{row}\n")
}

#[test]
fn quota_keeps_the_highest_reading_of_an_hour_and_flags_a_reset() {
    let home = TempDir::new().unwrap();
    let rows = [
        quota_row(T10 + 10, 10.0, 1.0, T10 + 5 * HOUR),
        quota_row(T10 + 20, 30.0, 2.0, T10 + 5 * HOUR + 1),
        quota_row(T10 + 30, 20.0, 3.0, T10 + 5 * HOUR),
        quota_row(T10 + HOUR + 10, 5.0, 4.0, T10 + 10 * HOUR),
    ];
    write_text(
        &home
            .path()
            .join("plan/alpha-0123456789ab/quota/history/codex.jsonl"),
        &rows.concat(),
    );

    let stats = collect_global_stats(home.path());

    assert_eq!(stats.quota.len(), 1, "a provider without points is omitted");
    let series = &stats.quota[0];
    assert_eq!(
        (series.provider.as_str(), series.plan.as_deref()),
        ("codex", Some("newer"))
    );
    let points: Vec<(i64, &str, f64, bool)> = series
        .points
        .iter()
        .map(|p| (p.at - T10, p.window.as_str(), p.used_percent, p.reset))
        .collect();
    assert_eq!(
        points,
        [
            (20, "five-hour", 30.0, false),
            (30, "seven-day", 3.0, false),
            (HOUR + 10, "five-hour", 5.0, true),
            (HOUR + 10, "seven-day", 4.0, false),
        ]
    );
}

#[test]
fn a_linked_planning_directory_is_not_read() {
    let home = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    write_text(
        &outside.path().join("quota/history/claude.jsonl"),
        &quota_row(T10, 1.0, 2.0, T10 + HOUR),
    );
    write_text(
        &outside.path().join("summary-cost.jsonl"),
        &cost_line(T10, "button", 1),
    );
    fs::create_dir_all(home.path().join("plan/real")).unwrap();
    std::os::unix::fs::symlink(outside.path(), home.path().join("plan/linked")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("quota"),
        home.path().join("plan/real/quota"),
    )
    .unwrap();

    let stats = collect_global_stats(home.path());

    assert!(stats.quota.is_empty(), "{:?}", stats.quota);
    assert!(stats.upkeep.is_empty(), "{:?}", stats.upkeep);
}

fn cost_line(time: i64, trigger: &str, tokens: u64) -> String {
    let line = json!({
        "time": iso(time),
        "trigger": trigger,
        "summaries": ["s"],
        "level": "document",
        "model": "m",
        "tokens": { "fresh_input": tokens, "output": tokens },
    });
    format!("{line}\n")
}

#[test]
fn upkeep_sums_the_lines_of_one_hour_project_trigger_and_model() {
    let home = TempDir::new().unwrap();
    let lines = [
        cost_line(T10 + 5, "background", 2),
        cost_line(T10 + 3599, "background", 3),
        cost_line(T10 + HOUR, "background", 7),
    ];
    write_text(
        &home
            .path()
            .join("plan/alpha-0123456789ab/summary-cost.jsonl"),
        &lines.concat(),
    );

    let stats = collect_global_stats(home.path());

    let rows: Vec<(&str, i64, &str, u64, u64)> = stats
        .upkeep
        .iter()
        .map(|r| {
            (
                r.project.as_str(),
                r.at,
                r.trigger.as_str(),
                r.tokens.input,
                r.tokens.cache_read,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("alpha", T10, "background", 5, 0),
            ("alpha", T10 + HOUR, "background", 7, 0),
        ]
    );
}

/// 9999-12-31T23:59:59Z, the last second of the last four-digit year.
const LAST_SECOND: i64 = 253_402_300_799;

#[test]
fn readings_and_costs_after_the_year_9999_are_left_out() {
    let home = TempDir::new().unwrap();
    let project = home.path().join("plan/alpha-0123456789ab");
    let rows = [
        quota_row(T10, 10.0, 1.0, T10 + HOUR),
        quota_row(9_007_199_254_740_993, 20.0, 2.0, T10 + HOUR),
    ];
    write_text(&project.join("quota/history/claude.jsonl"), &rows.concat());
    // The offset puts the UTC time in the year 10000.
    let late = cost_line(T10, "button", 9).replace(&iso(T10), "9999-12-31T23:59:59-01:00");
    write_text(
        &project.join("summary-cost.jsonl"),
        &[cost_line(T10, "button", 1), late].concat(),
    );

    let stats = collect_global_stats(home.path());

    let at: Vec<i64> = stats.quota[0].points.iter().map(|p| p.at).collect();
    assert_eq!(at, [T10, T10]);
    let at: Vec<i64> = stats.upkeep.iter().map(|row| row.at).collect();
    assert_eq!(at, [T10]);
}

#[test]
fn a_record_with_any_time_outside_four_digit_years_is_unreadable() {
    const BEYOND: &str = "+10000-01-01T00:00:00Z";
    let home = TempDir::new().unwrap();
    let phases = || vec![span("executing", T10, T10 + 60)];
    let paths = [
        "/started_at",
        "/ended_at",
        "/stages/0/started_at",
        "/stages/0/completed_at",
        "/stages/0/phases/0/started_at",
        "/stages/0/phases/0/ended_at",
    ];
    let mut planted = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let id = format!("t{index}");
        let mut value = record(&id, T10 + HOUR, phases());
        *value.pointer_mut(path).expect(path) = json!(BEYOND);
        write_record(home.path(), &id, &value);
        planted.push(id);
    }
    let working = [(LAST_SECOND + 1, 30), (T10, LAST_SECOND)];
    for (index, (start, bucket_secs)) in working.into_iter().enumerate() {
        let id = format!("w{index}");
        let mut value = record(&id, T10 + HOUR, phases());
        value["working"] = json!({
            "start": start, "bucket_secs": bucket_secs,
            "main": [1], "subagent": [0], "codex": [0], "agy": [0],
        });
        write_record(home.path(), &id, &value);
        planted.push(id);
    }

    let stats = collect_global_stats(home.path());

    assert!(stats.plans.is_empty(), "{:?}", stats.plans);
    assert_eq!(stats.skipped.unreadable as usize, planted.len());
    for id in planted {
        assert_eq!(plan_record(home.path(), &id), None, "{id}");
    }
}

/// 0050-03-01T12:00:00Z, a Tuesday. A browser maps the years 0 to 99 to 1900 to 1999.
const YEAR_FIFTY: i64 = -60_584_155_200;

#[test]
fn the_displayable_times_start_at_the_first_second_of_year_1000() {
    let first = DateTime::parse_from_rfc3339("1000-01-01T00:00:00Z").unwrap();
    assert_eq!(*DISPLAYABLE_SECS.start(), first.timestamp());
    assert_eq!(*DISPLAYABLE_SECS.start(), -30_610_224_000);
    assert!(YEAR_FIFTY < *DISPLAYABLE_SECS.start());
}

#[test]
fn a_record_or_cost_line_in_the_years_before_1000_is_left_out() {
    let home = TempDir::new().unwrap();
    let phases = || vec![span("executing", T10, T10 + 60)];
    let paths = [
        "/started_at",
        "/stages/0/started_at",
        "/stages/0/phases/0/started_at",
    ];
    let mut planted = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let id = format!("y{index}");
        let mut value = record(&id, T10 + HOUR, phases());
        *value.pointer_mut(path).expect(path) = json!(iso(YEAR_FIFTY));
        write_record(home.path(), &id, &value);
        planted.push(id);
    }
    let id = "yw".to_string();
    let mut value = record(&id, T10 + HOUR, phases());
    value["working"] = json!({
        "start": YEAR_FIFTY, "bucket_secs": 30, "main": [1], "subagent": [0], "codex": [0],
        "agy": [0],
    });
    write_record(home.path(), &id, &value);
    planted.push(id);
    write_text(
        &home
            .path()
            .join("plan/alpha-0123456789ab/summary-cost.jsonl"),
        &[
            cost_line(T10, "button", 1),
            cost_line(YEAR_FIFTY, "button", 9),
        ]
        .concat(),
    );

    let stats = collect_global_stats(home.path());

    assert!(stats.plans.is_empty(), "{:?}", stats.plans);
    assert_eq!(stats.skipped.unreadable as usize, planted.len());
    let at: Vec<i64> = stats.upkeep.iter().map(|row| row.at).collect();
    assert_eq!(at, [T10]);
}

#[test]
fn a_copy_under_another_name_is_not_counted_a_second_time() {
    let home = TempDir::new().unwrap();
    let value = record("a", T10 + HOUR, Vec::new());
    write_record(home.path(), "a", &value);
    write_record(home.path(), "a-copy", &value);

    let stats = collect_global_stats(home.path());

    assert_eq!(stats.plans.len(), 1);
    assert_eq!(stats.skipped.unreadable, 1);
}

/// A record whose one stage covers `hours` whole hours.
fn long_record(id: &str, hours: i64) -> Value {
    let end = T10 + hours * HOUR;
    record(id, end, vec![span("executing", T10, end)])
}

#[test]
fn a_record_over_its_hour_limit_is_left_out_whole() {
    let home = TempDir::new().unwrap();
    write_record(home.path(), "fits", &long_record("fits", 20_000));
    write_record(home.path(), "over", &long_record("over", 20_001));
    // Spans on top of one another need few entries and much work.
    let stacked = vec![span("executing", T10, T10 + 15_000 * HOUR); 2];
    write_record(
        home.path(),
        "stacked",
        &record("stacked", T10 + HOUR, stacked),
    );

    let stats = collect_global_stats(home.path());

    let ids: Vec<&str> = stats.plans.iter().map(|p| p.plan_id.as_str()).collect();
    assert_eq!(ids, ["fits"]);
    assert_eq!(stats.plans[0].stages[0].hours.len(), 20_000);
    assert_eq!(stats.skipped.oversize, 2);
}

#[test]
fn the_payload_hour_budget_goes_to_the_newest_records_first() {
    let home = TempDir::new().unwrap();
    // 26 records of 20,000 entries against a budget of 500,000: the oldest does not fit,
    // and nothing is left for the record older still.
    for index in 0..26 {
        let id = format!("p{index:02}");
        let mut value = long_record(&id, 20_000);
        value["ended_at"] = json!(iso(T10 + 20_000 * HOUR + index));
        write_record(home.path(), &id, &value);
    }
    write_record(home.path(), "a-small", &record("a-small", T10, Vec::new()));

    let stats = collect_global_stats(home.path());

    assert_eq!(stats.plans.len(), 25);
    assert!(stats.plans.iter().all(|plan| plan.plan_id != "p00"));
    assert_eq!(stats.skipped.oversize, 2);
}

/// A record ending `index` seconds after the others, working one bucket of `bucket_secs`.
fn working_record(id: &str, index: i64, bucket_secs: i64) -> Value {
    let mut value = record(id, T10 + HOUR, Vec::new());
    value["ended_at"] = json!(iso(T10 + HOUR + index));
    value["working"] = json!({
        "start": T10 + 30, "bucket_secs": bucket_secs,
        "main": [1], "subagent": [2], "codex": [0], "agy": [0],
    });
    value
}

#[test]
fn working_series_go_on_the_grid_and_the_cell_budget_goes_to_the_newest_plans() {
    let home = TempDir::new().unwrap();
    // 30 days a plan against 200,000 cells: 23 fit, the two oldest keep their plan alone.
    for index in 0..25 {
        let id = format!("w{index:02}");
        let value = working_record(&id, index, 8_640 * 300 - 30);
        write_record(home.path(), &id, &value);
    }
    write_record(home.path(), "short", &working_record("short", 100, 90));
    write_record(home.path(), "none", &record("none", T10, Vec::new()));

    let stats = collect_global_stats(home.path());

    assert_eq!(stats.plans.len(), 27);
    let short = stats.plans.iter().find(|p| p.plan_id == "short").unwrap();
    let cells = short
        .working
        .as_ref()
        .expect("the newest series is carried");
    assert_eq!((cells.start, cells.cell_secs), (T10, 300));
    assert_eq!(
        (cells.main.as_slice(), cells.subagent.as_slice()),
        (&[1][..], &[2][..])
    );
    let left_out: Vec<&str> = stats
        .plans
        .iter()
        .filter(|plan| plan.working.is_none())
        .map(|plan| plan.plan_id.as_str())
        .collect();
    assert_eq!(left_out, ["w01", "w00", "none"]);
    assert_eq!(stats.skipped.working, 2);
    assert_eq!(stats.skipped.oversize, 0);
}
