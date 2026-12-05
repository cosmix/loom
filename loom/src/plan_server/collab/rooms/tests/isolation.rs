use super::super::{records, test_host::until};
use super::{
    harness::{Fixture, Tab},
    post, room,
};
use serde_json::json;

fn pasted(f: &Fixture, message: &str) -> bool {
    f.host
        .0
        .lock()
        .unwrap()
        .iter()
        .any(|text| text.contains(message))
}

#[test]
#[serial_test::serial]
fn test_stopped_waiting_opening_never_reaches_host_when_slot_frees() {
    let f = Fixture::new();
    f.bridge.enable_rooms(1);
    let ada = Tab::new(&f.ctx, "ada");
    f.role("ada", "editor");
    for id in ["running", "waiting"] {
        room(&f.ctx, "alpha", id);
    }
    let running = f.working(&ada, "running");
    ada.open(&f.ctx, "waiting");
    ada.send(
        &f.ctx,
        post(Some("waiting"), "pending", "do not paste", true),
    );
    let waiting = f
        .store
        .read(|db| records::chat(db, "waiting"))
        .unwrap()
        .unwrap()
        .session
        .unwrap();
    f.event(&waiting, "SessionStart", json!({"source":"startup"}));
    until(|| f.bridge.turn_slots().waiting.contains(&waiting));
    ada.send(
        &f.ctx,
        json!({"command":"interrupt","chat":"waiting","client_id":"stop"}),
    );
    let reply = ada.frame(|f| f["frame"] == "result" && f["client_id"] == "stop");
    assert_eq!(reply["ok"], true, "{reply}");
    let rows = f.store.read(|db| records::messages(db, "waiting")).unwrap();
    assert_eq!(rows[0].state, records::MessageState::Returned);
    f.event(&running, "Stop", json!({}));
    until(|| f.bridge.turn_slots().running.is_empty());
    // A subsequent successful paste proves the driver got past the released slot.
    ada.send(&f.ctx, post(Some("running"), "next", "next delivery", true));
    until(|| pasted(&f, "next delivery"));
    assert!(!pasted(&f, "do not paste"));
}

#[test]
#[serial_test::serial]
fn test_interleaved_kickoff_deltas_only_reach_starter() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let starter = Tab::new(&f.ctx, "ada");
    let editor = Tab::new(&f.ctx, "bo");
    f.role("bo", "editor");
    editor.open(&f.ctx, "room");
    let room_session = f.working(&editor, "room");
    editor.frame(|v| v["room"] == "turn" && v["delta"]["session"]["state"] == "working");
    starter.send(
        &f.ctx,
        json!({"command":"start","offer":"kickoff-small","client_id":"kick",
        "text":"private kickoff","attachments":[]}),
    );
    let reply = starter.frame(|v| v["frame"] == "result" && v["client_id"] == "kick");
    assert_eq!(reply["ok"], true, "{reply}");
    let kickoff = f
        .bridge
        .sessions()
        .into_iter()
        .find(|(s, _, _)| s != &room_session)
        .unwrap()
        .0;
    f.event(&kickoff, "SessionStart", json!({"source":"startup"}));
    until(|| pasted(&f, "private kickoff"));
    f.event(
        &kickoff,
        "UserPromptSubmit",
        json!({"prompt":"private kickoff"}),
    );
    starter.frame(|v| {
        v["frame"] == "session"
            && v["session_id"] == kickoff
            && v["delta"]["op"] == "session"
            && v["delta"]["session"]["state"] == "working"
    });
    f.event(&room_session, "Stop", json!({}));
    editor.frame(|v| {
        assert_ne!(
            v["session_id"], kickoff,
            "kickoff leaked to another tab: {v}"
        );
        v["room"] == "turn" && v["chat"] == "room" && v["delta"]["session"]["state"] == "idle"
    });
}

#[test]
#[serial_test::serial]
fn test_room_delivery_stop_after_late_opening_grant() {
    let f = Fixture::new();
    f.bridge.enable_rooms(1);
    let ada = Tab::new(&f.ctx, "ada");
    let viewer = Tab::new(&f.ctx, "viewer");
    f.role("ada", "editor");
    for id in ["running", "waiting"] {
        room(&f.ctx, "alpha", id);
    }
    let running = f.working(&ada, "running");
    viewer.open(&f.ctx, "waiting");
    ada.send(
        &f.ctx,
        post(Some("waiting"), "pending", "late opening", true),
    );
    let waiting = f
        .store
        .read(|db| records::chat(db, "waiting"))
        .unwrap()
        .unwrap()
        .session
        .unwrap();
    f.event(&waiting, "SessionStart", json!({"source":"startup"}));
    until(|| f.bridge.turn_slots().waiting.contains(&waiting));
    f.event(&running, "Stop", json!({}));
    until(|| {
        f.store.read(|db| records::messages(db, "waiting")).unwrap()[0].state
            == records::MessageState::Delivered
    });
    viewer.send(
        &f.ctx,
        json!({"command":"interrupt","chat":"waiting","client_id":"stop"}),
    );
    assert_eq!(viewer.frame(|v| v["frame"] == "result")["ok"], true);
    assert_eq!(
        f.store.read(|db| records::messages(db, "waiting")).unwrap()[0].state,
        records::MessageState::Returned
    );
}
