//! Who a message addresses: `@claude` and a slash command always reach Claude, an untagged
//! message does while its sender is in conversation with Claude, and talk between people
//! leaves Claude idle.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::super::{records::*, test_host::until};
use super::{
    harness::{Fixture, Tab},
    post, room,
};
use crate::plan_server::{
    hosted::identity::{Person, PersonId},
    records::people,
};

fn editor(f: &Fixture, name: &str) -> Tab {
    f.role(name, "editor");
    Tab::new(&f.ctx, name)
}

fn only_chat(f: &Fixture) -> ChatRecord {
    let mut chats = f.store.read(|db| chats_of(db, "alpha")).unwrap();
    assert_eq!(chats.len(), 1, "{chats:?}");
    chats.remove(0)
}

fn rows(f: &Fixture, chat: &str) -> Vec<MessageRow> {
    f.store.read(|db| messages(db, chat)).unwrap()
}

/// A chat opened with words for a person: naming someone other than Claude is talk
/// between people.
fn start_unaddressed(f: &Fixture, ada: &Tab) -> ChatRecord {
    ada.send(&f.ctx, post(None, "first", "@bo thinking out loud", false));
    ada.frame(|frame| frame["room"] == "accepted");
    only_chat(f)
}

fn know(f: &Fixture, id: &str, name: &str) {
    let person = Person {
        id: PersonId(id.into()),
        display_name: name.into(),
        avatar: None,
        email: None,
        groups: Vec::new(),
    };
    people::upsert_person(&f.store, &person, chrono::Utc::now()).unwrap();
}

fn mentioned(f: &Fixture, chat: &str) -> Vec<String> {
    let mut ids: Vec<String> = f
        .store
        .read(|db: &Connection| -> rusqlite::Result<Vec<String>> {
            db.prepare("SELECT x.person FROM chat_mentions x JOIN chat_messages m ON m.id = x.message WHERE m.chat = ?1")?
                .query_map([chat], |row| row.get(0))?
                .collect()
        })
        .unwrap();
    ids.sort();
    ids
}

#[test]
#[serial_test::serial]
fn test_start_for_a_person_creates_an_idle_chat_with_a_people_message() {
    let f = Fixture::new();
    let ada = editor(&f, "ada");
    let chat = start_unaddressed(&f, &ada);
    assert_eq!(chat.state, ChatState::Idle);
    assert_eq!(chat.session, None);
    let rows = rows(&f, &chat.id);
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].to_claude);
    assert_eq!(rows[0].state, MessageState::Posted);
    assert!(f.store.read(|db| queued(db, &chat.id)).unwrap().is_empty());
    assert!(f.store.read(|db| turns(db, &chat.id)).unwrap().is_empty());
    assert!(f.bridge.sessions().is_empty());
    assert!(f.host.0.lock().unwrap().is_empty());
}

#[test]
#[serial_test::serial]
fn test_start_with_claude_or_a_slash_command_addresses_claude() {
    for (text, addressed) in [
        ("@claude outline it", "@claude outline it"),
        ("/compact", "/compact"),
    ] {
        let f = Fixture::new();
        let ada = editor(&f, "ada");
        ada.send(
            &f.ctx,
            json!({"command":"post","chat":null,"feature":"alpha",
            "client_id":"first","text":text,"attachments":[]}),
        );
        let reply = ada.frame(|frame| frame["room"] == "accepted" || frame["frame"] == "result");
        assert_ne!(reply["ok"], false, "{text}: {reply}");
        let chat = only_chat(&f);
        let row = rows(&f, &chat.id).remove(0);
        assert!(row.to_claude, "{text}");
        assert_eq!(row.text, addressed);
        until(|| only_chat(&f).session.is_some());
    }
}

#[test]
#[serial_test::serial]
fn test_first_addressed_message_launches_a_session_carrying_the_earlier_messages() {
    let f = Fixture::new();
    let ada = editor(&f, "ada");
    let chat = start_unaddressed(&f, &ada);
    ada.send(
        &f.ctx,
        post(Some(&chat.id), "second", "now Claude, summarize", true),
    );
    until(|| only_chat(&f).session.is_some());
    let session = only_chat(&f).session.unwrap();
    f.event(&session, "SessionStart", json!({"source":"startup"}));
    until(|| !f.host.0.lock().unwrap().is_empty());
    let opening = f.host.0.lock().unwrap()[0].clone();
    assert!(opening.contains("thinking out loud"), "{opening}");
    assert!(opening.contains("now Claude, summarize"), "{opening}");
}

fn to_claude(f: &Fixture, chat: &str) -> Vec<bool> {
    rows(f, chat).iter().map(|row| row.to_claude).collect()
}

fn say(f: &Fixture, tab: &Tab, chat: &str, client: &str, text: &str) {
    tab.send(&f.ctx, post(Some(chat), client, text, false));
    tab.frame(|frame| frame["room"] == "accepted" && frame["client_id"] == client);
}

#[test]
#[serial_test::serial]
fn test_an_untagged_opening_asks_claude() {
    let f = Fixture::new();
    let ada = editor(&f, "ada");
    ada.send(&f.ctx, post(None, "first", "outline the glossary", false));
    ada.frame(|frame| frame["room"] == "accepted");
    let chat = only_chat(&f);
    let row = rows(&f, &chat.id).remove(0);
    assert!(row.to_claude);
    assert_eq!(row.text, "outline the glossary");
    until(|| only_chat(&f).session.is_some());
}

#[test]
#[serial_test::serial]
fn test_talk_between_people_never_queues_a_turn() {
    let f = Fixture::new();
    know(&f, "bo", "bo");
    let ada = editor(&f, "ada");
    let bo = editor(&f, "bo");
    let chat = start_unaddressed(&f, &ada);
    say(&f, &bo, &chat.id, "a", "claudette is not Claude");
    say(
        &f,
        &ada,
        &chat.id,
        "b",
        "agreed, and neither is mail@claude.dev",
    );
    say(&f, &bo, &chat.id, "c", "@ada take a look");
    assert!(f.store.read(|db| queued(db, &chat.id)).unwrap().is_empty());
    assert_eq!(to_claude(&f, &chat.id), [false; 4]);
    assert_eq!(only_chat(&f).session, None);
    assert!(f.bridge.sessions().is_empty());
}

#[test]
#[serial_test::serial]
fn test_a_follow_up_asks_claude_until_someone_else_speaks() {
    let f = Fixture::new();
    let ada = editor(&f, "ada");
    let bo = editor(&f, "bo");
    room(&f.ctx, "alpha", "room");
    say(&f, &bo, "room", "a", "@ada shall we start?");
    ada.send(&f.ctx, post(Some("room"), "b", "summarize section 2", true));
    ada.frame(|frame| frame["room"] == "accepted" && frame["client_id"] == "b");
    say(&f, &ada, "room", "c", "and make it shorter");
    say(&f, &bo, "room", "d", "wait for me");
    say(&f, &ada, "room", "e", "fine");
    assert_eq!(
        to_claude(&f, "room"),
        [false, true, true, false, false],
        "only Ada's request and her follow-up reach Claude"
    );
}

#[test]
#[serial_test::serial]
fn test_an_untagged_message_in_a_chat_that_wraps_up_is_for_the_people() {
    let f = Fixture::new();
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    f.store
        .write(|tx| set_chat_state(tx, "room", ChatState::WrappingUp))
        .unwrap();
    say(&f, &ada, "room", "a", "a note for whoever reads this later");
    assert_eq!(to_claude(&f, "room"), [false]);
}

#[test]
#[serial_test::serial]
fn test_an_untagged_message_is_for_the_people_while_claude_is_unavailable() {
    let f = Fixture::without_claude();
    let ada = editor(&f, "ada");
    ada.send(&f.ctx, post(None, "first", "outline the glossary", false));
    ada.frame(|frame| frame["room"] == "accepted");
    let chat = only_chat(&f);
    assert_eq!(chat.state, ChatState::Idle);
    say(&f, &ada, &chat.id, "second", "and the index");
    assert_eq!(to_claude(&f, &chat.id), [false, false]);
    assert!(f.bridge.sessions().is_empty());
    ada.send(
        &f.ctx,
        post(Some(&chat.id), "third", "@claude both, please", false),
    );
    let refused = ada.frame(|frame| frame["frame"] == "result");
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(to_claude(&f, &chat.id), [false, false]);
}

#[test]
fn test_the_removed_addressed_flag_is_refused() {
    let command = json!({"command":"post","chat":null,"feature":"alpha","client_id":"c",
        "text":"hi","attachments":[],"to_claude":true});
    assert!(
        serde_json::from_value::<crate::plan_server::wire::chat::ChatCommand>(command).is_err()
    );
}

#[test]
#[serial_test::serial]
fn test_a_typed_display_name_mentions_its_only_bearer() {
    let f = Fixture::new();
    know(&f, "bo", "Bo Lin");
    know(&f, "cy", "Cy");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    ada.send(
        &f.ctx,
        post(Some("room"), "m1", "hello @Bo Lin and @Nobody", false),
    );
    ada.frame(|frame| frame["room"] == "accepted");
    assert_eq!(mentioned(&f, "room"), ["bo"]);
}

#[test]
#[serial_test::serial]
fn test_an_ambiguous_typed_name_mentions_nobody_unless_picked() {
    let f = Fixture::new();
    know(&f, "s1", "Sam");
    know(&f, "s2", "Sam");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    ada.send(&f.ctx, post(Some("room"), "m1", "hi @Sam", false));
    ada.frame(|frame| frame["room"] == "accepted");
    assert!(mentioned(&f, "room").is_empty());
    let mut picked = post(Some("room"), "m2", "hi again @Sam", false);
    picked["mentions"] = json!(["s2"]);
    ada.send(&f.ctx, picked);
    ada.frame(|frame| frame["room"] == "accepted");
    assert_eq!(mentioned(&f, "room"), ["s2"]);
}

#[test]
#[serial_test::serial]
fn test_only_people_who_can_see_the_feature_are_mentioned() {
    let f = Fixture::new();
    know(&f, "bo", "Bo Lin");
    let at = |feature: &str| {
        super::super::post::mentioned(&f.ctx, &f.store, feature, "hi @bo lin", &[]).unwrap()
    };
    assert_eq!(at("alpha"), [PersonId("bo".into())]);
    assert!(at("not-a-feature").is_empty());
}

#[test]
#[serial_test::serial]
fn test_a_longer_typed_name_does_not_also_mention_its_prefix() {
    let f = Fixture::new();
    know(&f, "an", "Ana");
    know(&f, "al", "Ana Lee");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    ada.send(&f.ctx, post(Some("room"), "m1", "hi @Ana Lee", false));
    ada.frame(|frame| frame["room"] == "accepted");
    assert_eq!(mentioned(&f, "room"), ["al"]);
}

fn summary(tab: &Tab) -> Value {
    tab.frame(|frame| frame["type"] == "inbox" && frame["event"] == "summary")
}

fn inbox_tab(f: &Fixture, who: &str) -> Tab {
    let tab = Tab::new(&f.ctx, who);
    f.ctx.hub().open_frames(&tab.conn);
    let first = summary(&tab);
    assert_eq!(first["chat_mentions"], json!([]), "{first}");
    tab
}

#[test]
#[serial_test::serial]
fn test_opening_the_room_reads_its_mentions_and_pushes_the_summary() {
    let f = Fixture::new();
    crate::plan_server::collab::inbox::install(&f.ctx);
    know(&f, "ada", "ada");
    know(&f, "bo", "bo");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    let bo = inbox_tab(&f, "bo");
    ada.send(&f.ctx, post(Some("room"), "m1", "@bo look", false));
    let pushed = summary(&bo);
    assert_eq!(pushed["unread"], 1, "{pushed}");
    let mention = &pushed["chat_mentions"][0];
    assert_eq!(mention["chat"], "room");
    assert_eq!(mention["feature"], "alpha");
    assert_eq!(mention["title"], "room");
    assert_eq!(mention["count"], 1);
    assert_eq!(mention["authors"], json!(["ada"]));
    bo.open(&f.ctx, "room");
    let cleared = summary(&bo);
    assert_eq!(cleared["unread"], 0, "{cleared}");
    assert_eq!(cleared["chat_mentions"], json!([]));
}

#[test]
#[serial_test::serial]
fn test_a_mention_arriving_in_an_open_room_is_read_on_arrival() {
    let f = Fixture::new();
    crate::plan_server::collab::inbox::install(&f.ctx);
    know(&f, "ada", "ada");
    know(&f, "bo", "bo");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    let bo = inbox_tab(&f, "bo");
    bo.open(&f.ctx, "room");
    ada.send(&f.ctx, post(Some("room"), "m1", "@bo look", false));
    let pushed = summary(&bo);
    assert_eq!(pushed["unread"], 0, "{pushed}");
    assert_eq!(pushed["chat_mentions"], json!([]));
}

#[test]
#[serial_test::serial]
fn test_a_mention_to_someone_whose_socket_just_dropped_stays_unread() {
    let f = Fixture::new();
    crate::plan_server::collab::inbox::install(&f.ctx);
    know(&f, "ada", "ada");
    know(&f, "bo", "bo");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    let bo = inbox_tab(&f, "bo");
    let reading = Tab::new(&f.ctx, "bo");
    reading.open(&f.ctx, "room");
    f.ctx.hub().unregister(reading.conn.id);
    // Inside the 30 s leave grace the member is still listed but is no longer reading.
    super::super::room::tick(&f.ctx, std::time::Instant::now());
    ada.send(&f.ctx, post(Some("room"), "m1", "@bo look", false));
    let pushed = summary(&bo);
    assert_eq!(pushed["unread"], 1, "{pushed}");
}

#[test]
#[serial_test::serial]
fn test_a_numbered_name_mentions_its_bearer_and_not_the_bare_name() {
    let f = Fixture::new();
    know(&f, "d1", "Dana");
    know(&f, "d2", "Dana 2");
    let ada = editor(&f, "ada");
    room(&f.ctx, "alpha", "room");
    ada.send(
        &f.ctx,
        post(Some("room"), "m1", "over to @Dana 2, thanks", false),
    );
    ada.frame(|frame| frame["room"] == "accepted");
    assert_eq!(mentioned(&f, "room"), ["d2"]);
    ada.send(
        &f.ctx,
        post(Some("room"), "m2", "and @dana 20 means Dana", false),
    );
    ada.frame(|frame| frame["room"] == "accepted");
    assert_eq!(mentioned(&f, "room"), ["d1", "d2"]);
}
