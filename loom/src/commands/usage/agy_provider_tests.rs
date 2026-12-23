use std::collections::HashSet;
use std::path::Path;

use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};

use super::*;
use crate::native_worker::model::{
    NativeEvent, NativeManifest, Provider as WorkerProvider, NATIVE_DEADLINE_SECS,
};
use crate::native_worker::store::{create_invocation, EventLog};

type Turn = (&'static str, u64, u64, u64, u64, u64);

fn seed(work: &Path, stage: &str, serial: u8, turns: &[Turn]) {
    let manifest = NativeManifest {
        v: 1,
        stage_id: stage.into(),
        unit_id: format!("unit-{serial}"),
        invocation_id: format!("inv-{serial:032x}"),
        owner_session_id: "session-1".into(),
        workspace_root: work.join("project-dir"),
        brief_path: work.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: WorkerProvider::Agy,
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(work, &manifest, b"brief").expect("invocation");
    let mut log = EventLog::open(&dir).expect("journal");
    for (turn, input, cache_read, cache_write, output, thought) in turns {
        log.append(NativeEvent::Usage {
            turn_id: (*turn).into(),
            model: "gemini-helium".into(),
            effort: "high".into(),
            input: *input,
            cache_read: *cache_read,
            cache_write: *cache_write,
            output: *output,
            thought: *thought,
            child: None,
        })
        .expect("usage");
    }
}

fn since(days: i64) -> TimeRange {
    TimeRange {
        since: Utc::now() - Duration::days(days),
        until: None,
    }
}

#[test]
fn row_maps_every_field_and_project_is_a_basename() {
    let work = tempfile::tempdir().unwrap();
    seed(work.path(), "s1", 1, &[("p1", 100, 400, 30, 50, 20)]);
    let (rows, diagnostics) = normalize(&NativeThreads::load(Some(work.path())), &since(1), None);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].project, "project-dir");
    assert_eq!(rows[0].attribution.role.as_deref(), Some("agy"));
    assert_eq!(rows[0].tokens.resident_input_tokens, Some(530));
    assert_eq!(rows[0].provenance, ProvenanceStatus::MeasuredCanonical);
    assert_eq!(diagnostics.files_seen, 1);
    assert_eq!(diagnostics.missing_roots, 0);
}

#[test]
fn several_usage_events_of_one_turn_are_one_row_with_the_sum() {
    let work = tempfile::tempdir().unwrap();
    seed(
        work.path(),
        "s1",
        1,
        &[
            ("p1", 10, 40, 3, 5, 2),
            ("p1", 20, 10, 0, 7, 1),
            ("p2", 1, 0, 0, 1, 0),
        ],
    );
    let (rows, diagnostics) = normalize(&NativeThreads::load(Some(work.path())), &since(1), None);
    assert_eq!(rows.len(), 2);
    let p1 = rows
        .iter()
        .find(|row| {
            row.request_id
                .as_deref()
                .is_some_and(|id| id.ends_with(":p1"))
        })
        .expect("p1 row");
    assert_eq!(p1.tokens.fresh_input_tokens, Some(30));
    assert_eq!(p1.tokens.cache_read_input_tokens, Some(50));
    assert_eq!(p1.tokens.output_tokens, Some(12));
    assert_eq!(p1.tokens.thinking_output_tokens, Some(3));
    assert_eq!(diagnostics.files_seen, 1);
}

#[test]
fn rows_outside_the_range_are_dropped() {
    let work = tempfile::tempdir().unwrap();
    seed(work.path(), "s1", 1, &[("p1", 1, 0, 0, 1, 0)]);
    let future = TimeRange {
        since: Utc::now() + Duration::days(1),
        until: None,
    };
    let (rows, diagnostics) = normalize(&NativeThreads::load(Some(work.path())), &future, None);
    assert!(rows.is_empty());
    assert_eq!(diagnostics.files_seen, 0);
}

#[test]
fn stage_selection_keeps_only_the_selected_stage() {
    let work = tempfile::tempdir().unwrap();
    seed(work.path(), "alpha", 1, &[("p1", 1, 0, 0, 1, 0)]);
    seed(work.path(), "beta", 2, &[("p1", 2, 0, 0, 1, 0)]);
    let stages = HashSet::from(["beta".to_owned()]);
    let threads = NativeThreads::load(Some(work.path()));
    let (rows, _) = normalize(&threads, &since(1), Some(&stages));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].attribution.stage_id.as_deref(), Some("beta"));
}

#[test]
fn empty_stage_selection_reads_no_rows() {
    let work = tempfile::tempdir().unwrap();
    seed(work.path(), "alpha", 1, &[("p1", 1, 0, 0, 1, 0)]);
    let none = HashSet::new();
    let (rows, diagnostics) = normalize(
        &NativeThreads::load(Some(work.path())),
        &since(1),
        Some(&none),
    );
    assert!(rows.is_empty());
    assert_eq!(diagnostics.selection_unavailable, 0);
}

#[test]
fn thought_above_output_is_unknown_and_counted() {
    let work = tempfile::tempdir().unwrap();
    seed(work.path(), "s1", 1, &[("p1", 1, 0, 0, 5, 6)]);
    let (rows, diagnostics) = normalize(&NativeThreads::load(Some(work.path())), &since(1), None);
    assert_eq!(rows[0].tokens.thinking_output_tokens, None);
    assert_eq!(rows[0].tokens.output_tokens, Some(5));
    assert_eq!(diagnostics.invalid_thinking_rows, 1);
}

#[test]
fn all_zero_usage_is_zero_provenance() {
    let work = tempfile::tempdir().unwrap();
    seed(work.path(), "s1", 1, &[("p1", 0, 0, 0, 0, 0)]);
    let (rows, _) = normalize(&NativeThreads::load(Some(work.path())), &since(1), None);
    assert_eq!(rows[0].provenance, ProvenanceStatus::ZeroUsage);
}

#[test]
fn absent_root_reports_a_missing_root_and_no_rows() {
    let (rows, diagnostics) = normalize(&NativeThreads::load(None), &since(1), None);
    assert!(rows.is_empty());
    assert_eq!(diagnostics.missing_roots, 1);
}
