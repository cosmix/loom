//! Hosted room commands the other hosted tests leave out: the fetch grant controls, `close` and
//! `end`. Their solo twins are in `solo_room_commands.rs`.

use serde_json::json;

use super::{
    super::{room::in_room, room_commands::HOST_IS_THE_OPERATORS, test_host::until},
    harness::{Fixture, Tab},
    room,
    solo_room_commands::{fetch_card, fetch_granted, no_refusal},
};

/// A hosted room with `ada` as an editor in it, holding a working session.
fn working_room(f: &Fixture) -> (Tab, String) {
    room(&f.ctx, "alpha", "room");
    f.role("ada", "editor");
    let ada = Tab::new(&f.ctx, "ada");
    ada.open(&f.ctx, "room");
    let session = f.working(&ada, "room");
    (ada, session)
}

fn command(name: &str, request: &str) -> serde_json::Value {
    json!({"command":name,"chat":"room","request_id":request,"client_id":name})
}

#[test]
#[serial_test::serial]
fn a_hosted_planner_leaves_the_fetch_host_to_its_operator() {
    let f = Fixture::new();
    let (ada, session) = working_room(&f);
    let request = fetch_card(&f, &session, "https://docs.rs/serde");

    let refusal = ada.refused(&f.ctx, command("allow_fetch_host", &request));
    assert_eq!(refusal, HOST_IS_THE_OPERATORS);
    assert!(!fetch_granted(&f, &session));
}

#[test]
#[serial_test::serial]
fn a_hosted_asker_takes_the_fetch_grant_back_and_a_viewer_cannot() {
    let f = Fixture::new();
    let (ada, session) = working_room(&f);
    let request = fetch_card(&f, &session, "https://docs.rs/serde");
    ada.send(&f.ctx, command("allow_session_fetches", &request));
    assert_eq!(ada.result("allow_session_fetches")["ok"], true);
    until(|| fetch_granted(&f, &session));

    let viewer = Tab::new(&f.ctx, "viewer");
    viewer.open(&f.ctx, "room");
    let ask = json!({"command":"ask_fetches_again","chat":"room","client_id":"again"});
    viewer.refused(&f.ctx, ask.clone());
    assert!(fetch_granted(&f, &session), "a refused command revoked");

    ada.send(&f.ctx, ask);
    assert_eq!(ada.result("again")["ok"], true);
    until(|| !fetch_granted(&f, &session));
}

#[test]
#[serial_test::serial]
fn a_hosted_close_leaves_the_room() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    f.role("ada", "editor");
    let ada = Tab::new(&f.ctx, "ada");
    ada.open(&f.ctx, "room");
    assert!(in_room(&f.ctx, ada.conn.id, "room"));

    ada.send(&f.ctx, json!({"command":"close","chat":"room"}));
    assert!(no_refusal(&ada));
    assert!(!in_room(&f.ctx, ada.conn.id, "room"));
}

#[test]
#[serial_test::serial]
fn a_hosted_owner_ends_a_room_and_its_members_hear_it() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    f.role("ada", "owner");
    let ada = Tab::new(&f.ctx, "ada");
    ada.open(&f.ctx, "room");

    ada.send(
        &f.ctx,
        json!({"command":"end","chat":"room","client_id":"e"}),
    );
    // The room hears the end before the command's result.
    let ended = ada.frame(|v| v["room"] == "ended");
    assert_eq!(ada.result("e")["ok"], true);
    assert_eq!(ended["chat"], "room");
    assert_eq!(ended["cause"], "holder");
    assert_eq!(
        f.chat("room").state,
        super::super::records::ChatState::Ended
    );
}
