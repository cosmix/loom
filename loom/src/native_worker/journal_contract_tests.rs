//! Contract `the-journal-folds-the-new-events`.
//! Pins how the fold reads throttle and child events: the latest throttle wins,
//! a child keeps the title and parent it was given, and a terminal event leaves no
//! child live without marking one ended. A manifest without the subagent fields reads back unchanged.

use chrono::{DateTime, TimeZone, Utc};

use crate::native_worker::index::fold;
use crate::native_worker::model::{
    EventRecord, NativeEvent, NativeManifest, NativeUnitState, Outcome,
};

const MANIFEST: &str = r#"{"v":1,"stage_id":"stage","unit_id":"unit","invocation_id":"inv-00000000000000000000000000000001","owner_session_id":"session","workspace_root":"/workspace","brief_path":"/workspace/brief.md","brief_sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","model":"gpt-5.4","effort":"high","deadline_secs":1500,"created_at":"2026-01-01T00:00:00Z"}"#;

fn at(second: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(second, 0).unwrap()
}

fn stamp(events: &[NativeEvent]) -> Vec<EventRecord> {
    events
        .iter()
        .enumerate()
        .map(|(index, event)| EventRecord {
            seq: index as u64 + 1,
            at: at(index as i64 + 1),
            event: event.clone(),
        })
        .collect()
}

fn child(id: &str, title: Option<&str>, parent: Option<&str>, live: bool) -> NativeEvent {
    NativeEvent::Child {
        id: id.into(),
        title: title.map(Into::into),
        parent: parent.map(Into::into),
        live,
    }
}

/// Reads the manifest text that has no subagent fields and writes it back.
fn manifest_without_subagent_fields() -> NativeManifest {
    let manifest: NativeManifest = serde_json::from_str(MANIFEST).unwrap();
    assert!(
        !manifest.subagents,
        "a manifest without the field must read subagents as false"
    );
    assert_eq!(
        manifest.subagents_off, None,
        "a manifest without the field must read subagents_off as None"
    );
    assert_eq!(
        serde_json::to_string(&manifest).unwrap(),
        MANIFEST,
        "the manifest must serialize back to the same JSON"
    );
    manifest
}

fn journal() -> Vec<EventRecord> {
    stamp(&[
        NativeEvent::Throttled { will_retry: false },
        NativeEvent::Throttled { will_retry: true },
        child("c1", Some("a"), None, true),
        child("c1", None, None, false),
        child("c1", None, None, true),
        child("c1", None, None, false),
        child("c2", None, Some("c1"), true),
        NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "done".into(),
        },
    ])
}

fn assert_final_state(state: &NativeUnitState) {
    assert_eq!(
        state.throttle,
        Some((at(2), true)),
        "throttle must hold the latest throttle event (event 2)"
    );
    let ids: Vec<&str> = state.children.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        ["c1", "c2"],
        "children must be c1 then c2, in first-seen order"
    );

    let c1 = &state.children[0];
    assert_eq!(
        c1.title.as_deref(),
        Some("a"),
        "c1 must keep its first title after later events without one"
    );
    assert_eq!(c1.parent, None, "c1 must have no parent");
    assert!(
        !c1.live,
        "c1 must not be live after its final not-live event"
    );
    assert!(c1.ended, "c1 must be ended by its stream");
    assert_eq!(c1.first_seen, at(3), "c1 must be first seen at event 3");

    let c2 = &state.children[1];
    assert_eq!(c2.parent.as_deref(), Some("c1"), "c2 must keep its parent");
    assert!(!c2.live, "the terminal must end c2 as live false");
    assert!(
        !c2.ended,
        "the terminal must not mark c2 ended: its stream never ended it"
    );
    assert_eq!(c2.first_seen, at(7), "c2 must be first seen at event 7");
}

#[test]
fn the_journal_folds_the_new_events() {
    let manifest = manifest_without_subagent_fields();
    let records = journal();
    assert_final_state(&fold(manifest.clone(), &records));

    let before_c1_end = fold(manifest.clone(), &records[..5]);
    assert!(
        before_c1_end.children[0].live,
        "a re-run c1 (event 5) must be live"
    );
    assert!(
        !before_c1_end.children[0].ended,
        "a re-run c1 (event 5) must not be ended"
    );

    let before_terminal = fold(manifest, &records[..7]);
    assert!(
        before_terminal.children[1].live,
        "c2 must be live after event 7"
    );
}
