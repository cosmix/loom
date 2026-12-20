//! The working-agent series of a record: where it comes from, how it is bounded
//! and what a record without one still does.

use super::build::assemble;
use super::record::{ModelStats, PlanStatsRecord, WorkingStats, MAX_RECORD_BYTES};
use super::sanitize::{is_displayable, sanitize, DISPLAYABLE_SECS};
use super::tests_fixture::*;
use crate::models::stage::StageStatus;
use crate::tokens::plan_totals::{PlanTokens, AGY_LANE};
use crate::tokens::working::{WorkingHistory, MAX_HISTORY_LEN};
use crate::tokens::{TokenUsage, WorkingCounts};

fn history(unit: i64, len: usize, value: impl Fn(usize) -> u32) -> WorkingHistory {
    let column: Vec<u32> = (0..len).map(value).collect();
    WorkingHistory {
        start: 59_617_440,
        unit,
        counts: WorkingCounts {
            main: column.clone(),
            subagent: column.clone(),
            codex: column.clone(),
            agy: column,
        },
    }
}

fn record_with(working: Option<WorkingHistory>) -> PlanStatsRecord {
    let tokens = PlanTokens {
        working,
        ..two_lane_tokens()
    };
    let stages = vec![finished("build", 0, 600, 500)];
    let name = "Demo plan".to_string();
    assemble(&run(), name, stages, &tokens, &Default::default()).unwrap()
}

#[test]
fn the_record_carries_the_whole_run_series_from_its_first_bucket() {
    let record = record_with(Some(history(1, 4, |n| n as u32)));

    let working = record.working.expect("a series");

    assert_eq!(working.start, 59_617_440 * 30);
    assert_eq!(working.bucket_secs, 30);
    assert_eq!(working.main, [0, 1, 2, 3]);
    assert_eq!(working.subagent, [0, 1, 2, 3]);
    assert_eq!(working.codex, [0, 1, 2, 3]);
    assert_eq!(working.agy, [0, 1, 2, 3]);
}

#[test]
fn a_history_with_a_longer_unit_gives_longer_buckets() {
    let record = record_with(Some(history(4, 3, |n| n as u32 + 1)));

    assert_eq!(record.working.expect("a series").bucket_secs, 120);
}

#[test]
fn a_record_without_a_series_omits_the_field_and_parses_back() {
    let record = record_with(None);

    let value = serde_json::to_value(&record).unwrap();
    assert!(value.as_object().unwrap().get("working").is_none());
    let parsed = PlanStatsRecord::from_json(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(parsed.working, None);
    assert_eq!(parsed, record);
}

#[test]
fn a_record_with_a_series_round_trips_and_names_exactly_the_wire_fields() {
    let record = record_with(Some(history(1, 2, |n| n as u32 + 1)));

    let value = serde_json::to_value(&record).unwrap();
    assert_eq!(
        value["working"],
        serde_json::json!({
            "start": 59_617_440_i64 * 30, "bucket_secs": 30,
            "main": [1, 2], "subagent": [1, 2], "codex": [1, 2], "agy": [1, 2]
        })
    );
    let parsed = PlanStatsRecord::from_json(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert_eq!(parsed, record);
}

#[test]
fn a_record_over_the_bound_merges_working_buckets_by_maximum_and_keeps_its_phases() {
    let loud = 4_000_000_000;
    let alternating = history(1, MAX_HISTORY_LEN, |n| loud - (n % 2) as u32);
    let mut tokens = PlanTokens {
        working: Some(alternating),
        ..two_lane_tokens()
    };
    let stages = vec![finished("build", 0, 600, 500)];
    let none = Default::default();
    let plain = assemble(&run(), "Demo".to_string(), stages.clone(), &tokens, &none).unwrap();

    let fitted = plain.working.as_ref().expect("a series");

    assert!(plain.to_json().unwrap().len() <= MAX_RECORD_BYTES);
    assert_eq!(fitted.bucket_secs, 60, "one merge was enough");
    assert_eq!(fitted.main.len(), MAX_HISTORY_LEN / 2);
    assert!(
        fitted.main.iter().all(|count| *count == loud),
        "maximum, not sum"
    );
    assert_eq!(fitted.start, 59_617_440 * 30);
    assert_eq!(plain.stages[0].phases.len(), 1, "phases outrank the series");
    tokens.working = None;
    let without = assemble(&run(), "Demo".to_string(), stages, &tokens, &none).unwrap();
    assert_eq!(without.stages, plain.stages);
}

#[test]
fn a_planted_series_is_bounded_and_made_equal_before_it_is_shown() {
    let mut record = record_with(None);
    record.working = Some(WorkingStats {
        start: -5,
        bucket_secs: 0,
        main: vec![7; 3],
        subagent: vec![9],
        codex: vec![1; MAX_HISTORY_LEN + 5],
        agy: vec![2; 2],
    });

    sanitize(&mut record);

    let working = record.working.expect("a series");
    assert_eq!((working.start, working.bucket_secs), (0, 30));
    for column in [
        &working.main,
        &working.subagent,
        &working.codex,
        &working.agy,
    ] {
        assert_eq!(column.len(), MAX_HISTORY_LEN);
    }
    assert_eq!(working.main[..4], [7, 7, 7, 0]);
    assert_eq!(working.agy[..3], [2, 2, 0]);
}

#[test]
fn a_planted_agy_column_that_is_the_longest_is_bounded_and_made_equal() {
    let mut record = record_with(None);
    record.working = Some(WorkingStats {
        start: 0,
        bucket_secs: 30,
        main: vec![7; 2],
        subagent: vec![9],
        codex: vec![1],
        agy: vec![3; MAX_HISTORY_LEN + 5],
    });

    sanitize(&mut record);

    let working = record.working.expect("a series");
    for column in [
        &working.main,
        &working.subagent,
        &working.codex,
        &working.agy,
    ] {
        assert_eq!(column.len(), MAX_HISTORY_LEN);
    }
    assert!(working.agy.iter().all(|count| *count == 3));
    assert_eq!(working.main[..3], [7, 7, 0]);
}

#[test]
fn a_record_with_an_agy_model_row_is_displayable() {
    let mut record = record_with(None);
    record.models.push(ModelStats {
        model: "gemini-helium".to_string(),
        effort: Some("high".to_string()),
        lane: AGY_LANE.to_string(),
        agents: 1,
        tokens: TokenUsage::default(),
    });

    assert!(is_displayable(&record));
}

#[test]
fn a_record_with_a_gemini_lane_row_is_not_displayable() {
    let mut record = record_with(None);
    record.models.push(ModelStats {
        model: "gemini-helium".to_string(),
        effort: Some("high".to_string()),
        lane: "gemini".to_string(),
        agents: 1,
        tokens: TokenUsage::default(),
    });

    assert!(!is_displayable(&record));
}

#[test]
fn a_series_whose_agy_column_runs_past_the_displayable_range_is_refused() {
    let mut record = record_with(None);
    record.working = Some(WorkingStats {
        start: *DISPLAYABLE_SECS.end() - 10,
        bucket_secs: 30,
        main: vec![1],
        subagent: vec![1],
        codex: vec![1],
        agy: vec![1; 3],
    });

    assert!(!is_displayable(&record));
}

#[test]
fn a_plan_that_never_ran_has_no_series() {
    let skipped = vec![stage("a", StageStatus::Skipped)];

    let (name, tokens) = ("None".to_string(), PlanTokens::default());
    let record = assemble(&run(), name, skipped, &tokens, &Default::default()).unwrap();

    assert_eq!(record.working, None);
}
