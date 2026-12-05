use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

use super::live_presence::{LivePresenceMessage, Location, PresenceCommand};

fn round_trip<T: DeserializeOwned + Serialize>(group: &str) {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/live-presence.json")).unwrap();
    for frame in fixture[group].as_array().unwrap() {
        let mut expected = frame.as_object().unwrap().clone();
        assert_eq!(expected.remove("type"), Some(json!("live_presence")));
        let expected = Value::Object(expected);
        let message: T = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(serde_json::to_value(message).unwrap(), expected);
    }
}

#[test]
fn test_live_presence_fixture_matches_both_wire_copies() {
    assert_eq!(
        include_str!("fixtures/live-presence.json"),
        include_str!("../../../../web/src/plan/api/fixtures/live-presence.json")
    );
}

#[test]
fn test_round_trip_presence_commands() {
    round_trip::<PresenceCommand>("commands");
}

#[test]
fn test_round_trip_presence_server_events() {
    round_trip::<LivePresenceMessage>("messages");
}

#[test]
fn test_same_page_ignores_editing_and_preserves_summary_mode() {
    let path = "product/alpha/index.md";
    let reading = Location::document(path, false);
    let editing = Location::document(path, true);
    let summary = Location::Document {
        path: path.into(),
        editing: false,
        summary: true,
    };
    assert!(reading.same_page(&editing));
    assert!(!reading.same_page(&summary));
    assert!(!reading.same_page(&Location::document("product/alpha/section_04.md", false)));
}
