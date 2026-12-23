use serde_json::json;

use super::super::{tests::manifest_fixture, NativeManifest, Outcome};
use super::{NativeEvent, SETTLEMENT_TEXT_BYTES};

#[test]
fn a_throttled_event_round_trips() {
    let text = r#"{"kind":"throttled","will_retry":true}"#;
    let event: NativeEvent = serde_json::from_str(text).unwrap();
    assert_eq!(event, NativeEvent::Throttled { will_retry: true });
    assert_eq!(serde_json::to_string(&event).unwrap(), text);
}

#[test]
fn a_child_event_round_trips_with_and_without_a_title_and_a_parent() {
    let cases = [
        (
            json!({"kind":"child","id":"c1","live":true}),
            NativeEvent::Child {
                id: "c1".into(),
                title: None,
                parent: None,
                live: true,
            },
        ),
        (
            json!({"kind":"child","id":"c2","title":"a","parent":"c1","live":false}),
            NativeEvent::Child {
                id: "c2".into(),
                title: Some("a".into()),
                parent: Some("c1".into()),
                live: false,
            },
        ),
    ];
    for (json, expected) in cases {
        let event: NativeEvent = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(event, expected);
        assert_eq!(serde_json::to_value(&event).unwrap(), json);
    }
}

#[test]
fn a_usage_event_without_child_reads_as_the_workers_own() {
    let json = json!({
        "kind": "usage",
        "turn_id": "t",
        "model": "gemini-helium",
        "effort": "high",
        "input": 10,
        "cache_read": 2,
        "cache_write": 1,
        "output": 5,
        "thought": 3,
    });
    let event: NativeEvent = serde_json::from_value(json.clone()).unwrap();
    assert!(matches!(event, NativeEvent::Usage { child: None, .. }));
    assert_eq!(serde_json::to_value(&event).unwrap(), json);
}

#[test]
fn a_manifest_without_the_subagent_fields_reads_them_off() {
    let json = manifest_fixture();
    let manifest: NativeManifest = serde_json::from_value(json.clone()).unwrap();
    assert!(!manifest.subagents);
    assert_eq!(manifest.subagents_off, None);
    assert_eq!(serde_json::to_value(&manifest).unwrap(), json);
}

#[test]
fn settlement_text_is_still_clamped() {
    let event = NativeEvent::Terminal {
        outcome: Outcome::Failed,
        reason: "a".repeat(SETTLEMENT_TEXT_BYTES + 1),
    };
    assert_eq!(
        event.clamp_settlement_text(),
        NativeEvent::Terminal {
            outcome: Outcome::Failed,
            reason: "a".repeat(SETTLEMENT_TEXT_BYTES),
        }
    );
}
