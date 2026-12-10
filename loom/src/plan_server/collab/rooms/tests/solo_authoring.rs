//! Who holds solo authoring, how many turns run, and the one session outside a feature.

use serde_json::{json, Value};

use super::{
    super::{records::ChatState, test_host::until},
    harness::{project_with_alpha, Fixture, Tab, HOLDS},
    post, room,
};
use crate::plan_session::bridge::{EndCause, EndMode};

const SECOND_OUTSIDE: &str = "A chat outside a feature is already open. End it first.";
const COMPOSER: &str = "Use the room's composer.";
const NO_FEATURE: &str = "No feature here.";

#[test]
#[serial_test::serial]
fn a_cap_of_one_runs_two_chats_in_turn() {
    let tmp = project_with_alpha();
    std::fs::write(tmp.path().join("config.toml"), "[plan]\nclaude_turns = 1\n").unwrap();
    let f = Fixture::solo_in(tmp);
    let a = Tab::solo(&f.ctx);
    let chat = a.accepted(&f.ctx, post(None, "c1", "alpha one", false));
    let other = a.accepted(&f.ctx, post(None, "c2", "alpha two", false));
    let (one, two) = (f.session_of(&chat), f.session_of(&other));
    let first = f.pasted(&one, "alpha one");
    f.event(&two, "SessionStart", json!({"source":"startup"}));
    until(|| f.bridge.turn_slots().waiting == [two.clone()]);
    assert_eq!(f.bridge.turn_slots().running, std::slice::from_ref(&one));

    f.submit(&chat, &one, &first);
    f.event(&one, "Stop", json!({}));
    f.paste_with("alpha two");
}

#[test]
#[serial_test::serial]
fn ending_one_of_two_chats_keeps_authoring() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let chat = a.accepted(&f.ctx, post(None, "c1", "one", false));
    let other = a.accepted(&f.ctx, post(None, "c2", "two", false));
    let ended = f.session_of(&chat);
    f.session_of(&other);

    a.send(&f.ctx, json!({"command":"end","chat":chat}));
    until(|| f.chat(&chat).state == ChatState::Ended);
    until(|| !f.session_ids().contains(&ended));

    assert!(f.ctx.authoring().is_holder(&a.conn.browser));
    let b = Tab::solo(&f.ctx);
    let refusal = b.refused(&f.ctx, post(None, "b1", "mine", false));
    assert!(refusal.starts_with(HOLDS), "{refusal}");
}

#[test]
#[serial_test::serial]
fn a_refused_first_post_gives_authoring_back() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    assert_eq!(a.refused(&f.ctx, post_to("nope", "c1")), NO_FEATURE);
    assert!(f.ctx.authoring().holder_browser().is_none());
    let b = Tab::solo(&f.ctx);
    b.accepted(&f.ctx, post(None, "b1", "mine", false));
}

fn post_to(feature: &str, client: &str) -> Value {
    let mut command = post(None, client, "hello", false);
    command["feature"] = json!(feature);
    command
}

#[test]
#[serial_test::serial]
fn a_failed_room_launch_gives_authoring_back() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    f.bridge.pause_authoring("A pressure run is in progress.");
    a.accepted(&f.ctx, post(None, "c1", "no launch", false));
    assert_eq!(a.result("c1")["ok"], false);
    assert!(f.ctx.authoring().holder_browser().is_none());
    f.bridge.resume_authoring();
    let b = Tab::solo(&f.ctx);
    b.accepted(&f.ctx, post(None, "b1", "mine", false));
}

#[test]
#[serial_test::serial]
fn a_send_to_a_rooms_session_is_refused() {
    hosted_room_send_is_refused();
    solo_room_send_is_refused();
}

fn hosted_room_send_is_refused() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    f.role("ada", "editor");
    let ada = Tab::new(&f.ctx, "ada");
    ada.open(&f.ctx, "room");
    let session = f.working(&ada, "room");
    send_is_refused(&f, &ada, "room", &session);
}

fn solo_room_send_is_refused() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "hello");
    send_is_refused(&f, &a, &id, &session);
}

fn send_is_refused(f: &Fixture, tab: &Tab, chat: &str, session: &str) {
    let send = json!({"command":"send","session":session,"client_id":"sneak",
        "text":"sneak in","attachments":[]});
    assert_eq!(tab.refused(&f.ctx, send), COMPOSER);
    assert!(f.messages(chat).iter().all(|m| m.text != "sneak in"));
}

fn start(client: &str) -> Value {
    json!({"command":"start","client_id":client,"text":"plan something","attachments":[]})
}

#[test]
#[serial_test::serial]
fn a_second_solo_session_outside_a_feature_is_refused() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    a.send(&f.ctx, start("k1"));
    assert_eq!(a.result("k1")["ok"], true);
    let lone = f.session_ids().remove(0);

    assert_eq!(a.refused(&f.ctx, start("k2")), SECOND_OUTSIDE);
    assert_eq!(f.session_ids(), std::slice::from_ref(&lone));
    a.accepted(&f.ctx, post(None, "c1", "in a feature", false));
    until(|| f.session_ids().len() == 2);

    f.bridge
        .end(&lone, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    until(|| !f.session_ids().contains(&lone));
    a.send(&f.ctx, start("k3"));
    assert_eq!(a.result("k3")["ok"], true);
}

#[test]
#[serial_test::serial]
fn a_solo_post_to_an_unknown_feature_is_refused() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    assert_eq!(a.refused(&f.ctx, post_to("ghost", "c1")), NO_FEATURE);
    assert_eq!(f.stored_chats(), 0);
}

#[test]
#[serial_test::serial]
fn a_solo_start_naming_a_feature_is_refused() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let mut command = start("k1");
    command["feature"] = json!("alpha");
    assert_eq!(a.refused(&f.ctx, command), COMPOSER);
    assert!(f.session_ids().is_empty());
}
