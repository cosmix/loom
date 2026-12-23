//! Contract: a plan statistics record keeps its agy model row and its agy
//! working column through the archive.

use chrono::{Duration, TimeZone, Utc};

use super::record::SCHEMA_VERSION;
use super::{publish, scan_archive, ModelStats, PlanStatsRecord, WorkingStats};
use crate::tokens::TokenUsage;

const PLAN_ID: &str = "20261121T120000Z-plan-agy-demo-6c2e1f0a-8b3d-4e5f-9a7b-1c2d3e4f5a6b";

fn tokens() -> TokenUsage {
    TokenUsage {
        input: 10,
        cache_write: 20,
        cache_read: 30,
        output: 40,
    }
}

fn record() -> PlanStatsRecord {
    let noon = Utc.with_ymd_and_hms(2026, 11, 21, 12, 0, 0).unwrap();
    PlanStatsRecord {
        schema_version: SCHEMA_VERSION,
        plan_id: PLAN_ID.to_string(),
        plan_name: "Agy demo".to_string(),
        project: None,
        started_at: noon,
        ended_at: noon + Duration::seconds(600),
        wall_secs: 600,
        execution_secs: 300,
        totals: tokens(),
        stages: Vec::new(),
        models: vec![ModelStats {
            model: "gemini-helium".to_string(),
            effort: Some("high".to_string()),
            lane: "agy".to_string(),
            agents: 1,
            tokens: tokens(),
        }],
        languages: None,
        working: Some(WorkingStats {
            start: noon.timestamp(),
            bucket_secs: 30,
            main: vec![1, 1, 1],
            subagent: vec![0, 0, 0],
            codex: vec![0, 0, 0],
            agy: vec![0, 1, 1],
        }),
        waits: None,
        native_children_unreported: None,
    }
}

#[test]
fn plan_stats_keep_the_agy_lane() {
    let home = tempfile::TempDir::new().unwrap();
    let written = record();
    publish(&written, home.path()).expect("publish");

    let scan = scan_archive(home.path(), 10);

    assert_eq!(scan.unreadable, 0, "the record is readable");
    assert_eq!(scan.records.len(), 1, "the record is kept");
    let read = &scan.records[0];
    let agy: Vec<_> = read.models.iter().filter(|row| row.lane == "agy").collect();
    assert_eq!(agy.len(), 1, "the agy model row is kept: {:?}", read.models);
    assert_eq!(agy[0].model, "gemini-helium");
    assert_eq!(agy[0].tokens, tokens());
    let working = read.working.as_ref().expect("the working series is kept");
    assert_eq!(working.agy, vec![0, 1, 1]);
}
