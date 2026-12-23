//! Tests for wait/shift totals and `native_children_unreported` in `PlanStatsRecord`.

use std::collections::BTreeMap;
use std::fs;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::build::waits::unreported_field;
use super::build::{assemble, build};
use super::record::{PlanStatsRecord, ProviderWaitStats, WaitStats, WaitSum};
use super::sanitize::{sanitize, MAX_SAFE_INTEGER};
use super::tests_fixture::{finished, run, two_lane_tokens, work_dir, PLAN_ID, PLAN_TABLE};
use crate::models::stage::Implementer;
use crate::units::waits::{self, ShiftReason, WaitReason};

fn zero_provider() -> ProviderWaitStats {
    ProviderWaitStats {
        behind_limit: WaitSum { secs: 0, count: 0 },
        behind_ceiling: WaitSum { secs: 0, count: 0 },
        shifted_leading: 0,
        shifted_no_room: 0,
        shifted_unavailable: 0,
    }
}

fn zero_waits() -> WaitStats {
    WaitStats {
        stages: WaitSum { secs: 0, count: 0 },
        claude: zero_provider(),
        codex: zero_provider(),
        agy: zero_provider(),
    }
}

fn sample_assembled() -> PlanStatsRecord {
    assemble(
        &run(),
        "Demo plan".to_owned(),
        vec![finished("build", 0, 600, 500)],
        &two_lane_tokens(),
        &BTreeMap::new(),
    )
    .unwrap()
}

#[test]
fn the_record_carries_the_run_wait_and_shift_totals() {
    let root = TempDir::new().unwrap();
    let dir = work_dir(root.path(), PLAN_TABLE, &[finished("build", 0, 600, 500)]);

    waits::note_stage_wait(&dir, "demo", 30).unwrap();
    waits::note_stage_wait(&dir, "demo", 60).unwrap();
    waits::note_worker_wait(
        &dir,
        "demo",
        Implementer::Codex,
        WaitReason::WorkingLimit,
        20,
    )
    .unwrap();
    waits::note_worker_wait(&dir, "demo", Implementer::Codex, WaitReason::Ceiling, 5).unwrap();
    waits::note_shift(
        &dir,
        "demo",
        Implementer::Claude,
        ShiftReason::LeadingSignal,
    )
    .unwrap();
    waits::note_shift(
        &dir,
        "demo",
        Implementer::Claude,
        ShiftReason::LeadingSignal,
    )
    .unwrap();
    waits::note_shift(&dir, "demo", Implementer::Claude, ShiftReason::NoRoom).unwrap();

    let record = build(&dir).unwrap();
    assert_eq!(
        record.waits,
        Some(WaitStats {
            stages: WaitSum { secs: 90, count: 2 },
            claude: ProviderWaitStats {
                shifted_leading: 2,
                shifted_no_room: 1,
                ..zero_provider()
            },
            codex: ProviderWaitStats {
                behind_limit: WaitSum { secs: 20, count: 1 },
                behind_ceiling: WaitSum { secs: 5, count: 1 },
                ..zero_provider()
            },
            agy: zero_provider(),
        })
    );
}

#[test]
fn a_run_that_never_waited_carries_zero_totals() {
    let root = TempDir::new().unwrap();
    let dir = work_dir(root.path(), PLAN_TABLE, &[finished("build", 0, 600, 500)]);

    let record = build(&dir).unwrap();
    assert_eq!(record.waits, Some(zero_waits()));
    let encoded: Value = serde_json::from_slice(&record.to_json().unwrap()).unwrap();
    assert!(encoded.get("waits").is_some(), "encoded: {encoded}");
}

#[test]
fn totals_of_another_plan_are_not_recorded() {
    let root = TempDir::new().unwrap();
    let dir = work_dir(root.path(), PLAN_TABLE, &[finished("build", 0, 600, 500)]);

    waits::note_stage_wait(&dir, "other-plan", 45).unwrap();
    waits::note_stage_wait(&dir, PLAN_ID, 30).unwrap();

    let record = build(&dir).unwrap();
    assert_eq!(record.waits, Some(zero_waits()));
}

#[test]
fn an_unreadable_wait_file_leaves_the_field_out_and_the_record_whole() {
    let root = TempDir::new().unwrap();
    let dir = work_dir(root.path(), PLAN_TABLE, &[finished("build", 0, 600, 500)]);
    let units = dir.join("units");
    fs::create_dir_all(&units).unwrap();
    fs::write(units.join("waits.json"), "not json").unwrap();

    let record = build(&dir).unwrap();
    assert_eq!(record.waits, None);
    assert_eq!(record.stages.len(), 1);
    assert_eq!(record.stages[0].id, "build");
}

#[test]
fn planted_wait_counts_are_clamped_to_what_a_browser_holds() {
    let mut record = sample_assembled();
    let mut waits = zero_waits();
    waits.stages = WaitSum {
        secs: u64::MAX,
        count: u64::MAX,
    };
    waits.codex.behind_limit = WaitSum {
        secs: u64::MAX,
        count: u64::MAX,
    };
    waits.codex.shifted_no_room = u64::MAX;
    record.waits = Some(waits);

    sanitize(&mut record);

    let clamped = record.waits.as_ref().unwrap();
    assert_eq!(clamped.stages.secs, MAX_SAFE_INTEGER);
    assert_eq!(clamped.stages.count, MAX_SAFE_INTEGER);
    assert_eq!(clamped.codex.behind_limit.secs, MAX_SAFE_INTEGER);
    assert_eq!(clamped.codex.behind_limit.count, MAX_SAFE_INTEGER);
    assert_eq!(clamped.codex.shifted_no_room, MAX_SAFE_INTEGER);
}

#[test]
fn a_record_with_waits_round_trips_and_an_unknown_wait_key_is_refused() {
    let mut record = sample_assembled();
    let mut waits = zero_waits();
    waits.stages = WaitSum { secs: 90, count: 2 };
    waits.claude.shifted_leading = 5;
    record.waits = Some(waits);

    let bytes = record.to_json().unwrap();
    assert_eq!(PlanStatsRecord::from_json(&bytes).unwrap(), record);

    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    value["waits"]["claude"]["extra"] = json!(1);
    let bad = serde_json::to_vec(&value).unwrap();
    assert!(PlanStatsRecord::from_json(&bad).is_err());
}

#[test]
fn an_unreported_count_is_recorded_only_when_not_zero() {
    assert_eq!(unreported_field(0), None);
    assert_eq!(unreported_field(4), Some(4));

    let mut record = sample_assembled();
    record.native_children_unreported = None;
    let without: Value = serde_json::from_slice(&record.to_json().unwrap()).unwrap();
    assert!(without.get("native_children_unreported").is_none());

    record.native_children_unreported = Some(4);
    let with_count: Value = serde_json::from_slice(&record.to_json().unwrap()).unwrap();
    assert_eq!(with_count["native_children_unreported"], 4);

    record.native_children_unreported = Some(u64::MAX);
    sanitize(&mut record);
    assert_eq!(record.native_children_unreported, Some(MAX_SAFE_INTEGER));
}
