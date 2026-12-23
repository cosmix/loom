//! Contracts of stage native-subagents; written by its contract writer.

use serde_json::{json, Value};

use super::test_support::{config, sent_all};
use super::*;

/// The `params.clientCapabilities` object of an `initialize` frame.
fn capabilities(frame: &Value) -> &Value {
    &frame["params"]["clientCapabilities"]
}

fn has_capabilities(frame: &Value) -> bool {
    capabilities(frame)
        .as_object()
        .is_some_and(|map| !map.is_empty())
}

#[test]
fn agy_handshake_off_is_todays() {
    let frame = wire::initialize(7, "test-version", false);
    let todays = json!({"jsonrpc": "2.0", "id": 7, "method": "initialize", "params": {
        "protocolVersion": 1,
        "clientCapabilities": {},
        "clientInfo": {"name": "loom", "version": "test-version"}
    }});
    assert_eq!(frame, todays);
    assert_eq!(frame.to_string(), todays.to_string());
    assert_machine_off_sends_todays_frame();
    assert_flag_on_adds_capabilities_only();
    assert_machine_on_sends_gated_frame();
}

fn assert_flag_on_adds_capabilities_only() {
    let off = wire::initialize(7, "test-version", false);
    let on = wire::initialize(7, "test-version", true);
    assert!(has_capabilities(&on), "flag on sends no capability: {on}");
    assert_ne!(capabilities(&on), capabilities(&off));
    assert_eq!(on["params"]["protocolVersion"], json!(1));
    let mut stripped = on.clone();
    stripped["params"]["clientCapabilities"] = json!({});
    assert_eq!(stripped, off);
}

/// The `initialize` frames `AcpMachine` sends at `Input::Start`.
fn initialize_frames(subagents: bool) -> Vec<Value> {
    let mut machine = AcpMachine::new(AcpConfig {
        subagents,
        ..config()
    });
    let actions = machine.step(Input::Start);
    sent_all(&actions, "initialize")
        .into_iter()
        .cloned()
        .collect()
}

/// The single `initialize` frame sent at start.
fn sole_initialize(subagents: bool) -> Value {
    let frames = initialize_frames(subagents);
    assert_eq!(frames.len(), 1, "{frames:?}");
    frames[0].clone()
}

fn assert_machine_off_sends_todays_frame() {
    let frame = sole_initialize(false);
    let id = frame["id"].as_u64().expect("numeric request id");
    assert_eq!(frame, wire::initialize(id, &config().client_version, false));
    assert_eq!(capabilities(&frame), &json!({}));
}

fn assert_machine_on_sends_gated_frame() {
    let frame = sole_initialize(true);
    let id = frame["id"].as_u64().expect("numeric request id");
    assert_eq!(frame, wire::initialize(id, &config().client_version, true));
    assert!(
        has_capabilities(&frame),
        "flag on sends no capability: {frame}"
    );
}
