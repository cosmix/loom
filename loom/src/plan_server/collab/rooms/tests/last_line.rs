//! The chat list's rows carry the last thing said, and are pushed again when it changes.

use serde_json::{json, Value};

use super::harness::{Fixture, Tab};
use super::{post, room};

fn first_row(list: &Value) -> &Value {
    &list["chats"][0]
}

#[test]
#[serial_test::serial]
fn test_list_row_follows_the_latest_person_message() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "r1");
    f.role("ada", "editor");
    f.role("bea", "commenter");
    let ada = Tab::new(&f.ctx, "ada");
    ada.send(&f.ctx, json!({"command":"list","feature":"alpha"}));
    let list = ada.frame(|frame| frame["room"] == "list");
    assert_eq!(first_row(&list)["last_message"], Value::Null);
    assert_eq!(first_row(&list)["ended_by"], Value::Null);

    let bea = Tab::new(&f.ctx, "bea");
    bea.send(
        &f.ctx,
        post(Some("r1"), "c1", "Please read **this** first", false),
    );
    let list =
        ada.frame(|frame| frame["room"] == "list" && !first_row(frame)["last_message"].is_null());
    let said = &first_row(&list)["last_message"];
    assert_eq!(said["author"]["id"], "bea");
    assert_eq!(said["by_claude"], false);
    assert_eq!(said["excerpt"], "Please read this first");
    assert_eq!(said["attachment"], Value::Null);
}

#[test]
#[serial_test::serial]
fn test_snapshot_chat_row_carries_the_last_message_too() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "r1");
    // A commenter's words are for the people: an editor alone in a chat is talking to Claude.
    f.role("ada", "commenter");
    let ada = Tab::new(&f.ctx, "ada");
    ada.send(&f.ctx, post(Some("r1"), "c1", "Hello there", false));
    let snapshot = ada.open(&f.ctx, "r1");
    assert_eq!(snapshot["chat"]["last_message"]["excerpt"], "Hello there");
}
