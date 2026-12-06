use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

use super::live_presence::{ChatRef, LivePresenceMessage, Location, PresenceCommand};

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
        chat: None,
    };
    assert!(reading.same_page(&editing));
    assert!(!reading.same_page(&summary));
    assert!(!reading.same_page(&Location::document("product/alpha/section_04.md", false)));
}

#[test]
fn test_same_page_ignores_an_open_chat_panel() {
    let path = "product/alpha/index.md";
    let with_chat = Location::Document {
        path: path.into(),
        editing: false,
        summary: false,
        chat: Some(ChatRef {
            id: "chat-6".into(),
            name: "Draft section 06".into(),
        }),
    };
    assert!(with_chat.same_page(&Location::document(path, true)));
    assert!(Location::document(path, false).same_page(&with_chat));
    assert!(!with_chat.same_page(&Location::chat("chat-6", "Draft section 06")));
    let text = serde_json::to_value(Location::document(path, false)).unwrap();
    assert!(text.get("chat").is_none(), "no chat field without a panel");
}
