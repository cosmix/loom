use serde_json::{json, Value};

use super::live::LiveCommand;
use super::message::PlanMessage;

#[test]
fn test_live_opened_fixture_matches_both_wire_copies() {
    assert_eq!(
        include_str!("fixtures/live-opened.json"),
        include_str!("../../../../web/src/plan/api/fixtures/live-opened.json")
    );
}

#[test]
fn test_round_trip_live_server_events() {
    for expected in [
        serde_json::from_str(include_str!("fixtures/live-opened.json")).unwrap(),
        json!({"type":"live","event":"edit_refused","channel":3,"reason":"locked"}),
        json!({"type":"live","event":"role_changed","feature":"f","role":"commenter"}),
        json!({"type":"live","event":"refused","path":"product/f/a.md","reason":"invalid"}),
        json!({"type":"live","event":"ack","channel":3,"state_vector":"AA=="}),
    ] {
        let message: PlanMessage = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(serde_json::to_value(message).unwrap(), expected);
    }
}

#[test]
fn test_round_trip_live_commands() {
    for expected in [
        json!({"command":"open","path":"product/f/a.md"}),
        json!({"command":"close","channel":3}),
    ] {
        let command: LiveCommand = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(serde_json::to_value(command).unwrap(), expected);
    }
}

#[test]
fn test_decode_live_rejects_unknown_fields() {
    let mut event: Value = serde_json::from_str(include_str!("fixtures/live-opened.json")).unwrap();
    event["unexpected"] = json!(true);
    assert!(serde_json::from_value::<PlanMessage>(event).is_err());
    let command = json!({"command":"close","channel":3,"path":"product/f/a.md"});
    assert!(serde_json::from_value::<LiveCommand>(command).is_err());
}
