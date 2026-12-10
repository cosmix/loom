//! A pressure run on a solo planner refuses every way to reach Claude (D13).

use std::sync::atomic::Ordering;

use serde_json::json;

use super::{
    super::records::{ChatState, MessageState},
    harness::{Fixture, Tab},
    post,
};
use crate::plan_session::kind::SessionKind;

const PRESSURE: &str = "A pressure run is in progress.";

#[test]
#[serial_test::serial]
fn a_pressure_run_refuses_every_message_for_claude() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    a.send(&f.ctx, start("k1"));
    assert_eq!(a.result("k1")["ok"], true);
    let lone = f.session_ids().remove(0);
    let flag = f.ctx.services().pressure_running();
    flag.0.store(true, Ordering::SeqCst);

    assert_eq!(
        a.refused(&f.ctx, post(None, "c1", "while running", false)),
        PRESSURE
    );
    assert_eq!(a.refused(&f.ctx, start("k2")), PRESSURE);
    let send = json!({"command":"send","session":lone,"client_id":"m1","text":"more",
        "attachments":[]});
    assert_eq!(a.refused(&f.ctx, send), PRESSURE);
    assert_eq!(f.stored_chats(), 0, "a refused post stores nothing");
    assert_eq!(f.session_ids(), [lone]);
}

fn start(client: &str) -> serde_json::Value {
    json!({"command":"start","client_id":client,"text":"plan a login page","attachments":[]})
}

#[test]
#[serial_test::serial]
fn a_post_accepted_as_a_run_starts_launches_no_session() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    f.bridge.pause_authoring(PRESSURE);
    let id = a.accepted(&f.ctx, post(None, "c1", "first words", false));
    let result = a.result("c1");
    assert_eq!(
        (&result["ok"], &result["error"]),
        (&json!(false), &json!(PRESSURE))
    );
    assert_eq!(f.chat(&id).state, ChatState::Idle);
    assert_eq!(f.messages(&id)[0].state, MessageState::Queued);
    let sessions = f.bridge.sessions();
    assert!(sessions
        .iter()
        .all(|(_, kind, _)| *kind != SessionKind::Authoring));

    f.bridge.resume_authoring();
    a.accepted(&f.ctx, post(Some(&id), "c2", "second words", false));
    delivers_first_before_second(&f, &id);
}

#[test]
#[serial_test::serial]
fn a_post_refused_as_a_run_starts_leaves_authoring_held_for_the_run() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let _run = f.ctx.services().leases().hold();
    f.bridge.pause_authoring(PRESSURE);
    a.accepted(&f.ctx, post(None, "c1", "first words", false));
    assert_eq!(a.result("c1")["ok"], false);
    assert!(f.ctx.authoring().is_holder(&a.conn.browser));
}

fn delivers_first_before_second(f: &Fixture, id: &str) {
    let session = f.session_of(id);
    let first = f.pasted(&session, "first words");
    assert!(!first.contains("second words"), "{first}");
    f.submit(id, &session, &first);
    f.event(&session, "Stop", json!({}));
    f.paste_with("second words");
}
