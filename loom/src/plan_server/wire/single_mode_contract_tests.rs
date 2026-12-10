//! Contracts of the chat wire with one chat implementation: every send names its session, and
//! the frames of the single chat (`snapshot`, `delta`) are no longer part of the wire.

use serde_json::{json, Value};

use super::chat::{ChatCommand, ChatFrame};

const SNAPSHOT: &str = include_str!("../../../../web/src/plan/api/fixtures/chat-snapshot.json");
const DELTAS: &str = include_str!("../../../../web/src/plan/api/fixtures/chat-deltas.json");

fn with_frame(mut object: Value, frame: &str) -> Value {
    let map = object.as_object_mut().expect("a fixture object");
    map.insert("frame".to_owned(), json!(frame));
    object
}

#[test]
fn a_send_without_a_session_does_not_parse() {
    let sessionless = json!({
        "command": "send", "client_id": "c", "text": "t", "attachments": [],
    });
    let refused = serde_json::from_value::<ChatCommand>(sessionless);
    assert!(
        refused.is_err(),
        "a send without a session parsed: {refused:?}"
    );

    let addressed = json!({
        "command": "send", "client_id": "c", "text": "t", "attachments": [],
        "session": "s-1",
    });
    let parsed = serde_json::from_value::<ChatCommand>(addressed).expect("an addressed send");
    let ChatCommand::Send { session, .. } = parsed else {
        panic!("the addressed send parsed as another command: {parsed:?}");
    };
    assert_eq!(session, "s-1");
}

#[test]
fn the_single_chat_frames_are_gone() {
    let snapshot: Value = serde_json::from_str(SNAPSHOT).expect("the snapshot fixture");
    let deltas: Value = serde_json::from_str(DELTAS).expect("the deltas fixture");
    let delta = deltas.as_array().expect("a delta list")[0].clone();

    let single = serde_json::from_value::<ChatFrame>(with_frame(snapshot.clone(), "snapshot"));
    assert!(single.is_err(), "a single-chat snapshot frame parsed");
    let single = serde_json::from_value::<ChatFrame>(with_frame(delta, "delta"));
    assert!(single.is_err(), "a single-chat delta frame parsed");

    let per_session = json!({
        "frame": "session_snapshot", "session_id": "s-1", "snapshot": snapshot,
    });
    let parsed = serde_json::from_value::<ChatFrame>(per_session);
    assert!(
        matches!(parsed, Ok(ChatFrame::SessionSnapshot { ref session_id, .. }) if session_id == "s-1"),
        "a session snapshot did not parse: {parsed:?}"
    );
}
