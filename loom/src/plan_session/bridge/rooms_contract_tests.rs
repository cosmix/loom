//! Contracts of the bridge in rooms mode: several chat sessions at once, a turn cap counted in
//! running turns, a withdrawn waiting message that is never pasted, and every session
//! publishing its own deltas under its id. A bridge that never called `enable_rooms` keeps
//! today's rules.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::fake_host::*;
use super::{BridgeError, SendOutcome};
use crate::plan_session::commands::CommandTable;
use crate::plan_session::kind::SessionKind::{Authoring, Summary};
use crate::plan_session::model::{ChatDelta, Item, SessionState};

const INITIALIZE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/plan_session/probe-notes/p2-side-initialize.side-loom-ui-disabled.jsonl"
));
const USAGE_CONTEXT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/plan_session/transcripts/p2-usage-context.jsonl"
));

fn rooms(turn_cap: u32) -> Harness {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(turn_cap);
    h
}

fn running(h: &Harness) -> Vec<String> {
    h.bridge.turn_slots().running
}

fn waiting(h: &Harness) -> Vec<String> {
    h.bridge.turn_slots().waiting
}

fn send(h: &Harness, s: &Sess, text: &str) -> String {
    match h.bridge.send(&s.id, text.to_owned(), Vec::new()).unwrap() {
        SendOutcome::Delivering { item_id } => item_id,
        SendOutcome::Queued { queue_id } => queue_id,
    }
}

/// The hook that confirms the paste of `text`: the session's turn starts.
fn confirm(h: &Harness, s: &Sess, text: &str) {
    h.spool(s, "UserPromptSubmit", json!({"prompt": text}));
    h.wait_state(s, SessionState::Working);
}

fn stop(h: &Harness, s: &Sess) {
    h.spool(s, "Stop", json!({}));
}

/// Nobody runs and nobody waits.
fn assert_free(h: &Harness) {
    wait_until("no running turn", || running(h).is_empty());
    assert!(waiting(h).is_empty(), "{:?}", waiting(h));
}

fn initialize_rows() -> Vec<Value> {
    let first = INITIALIZE.lines().next().expect("the initialize line");
    let answer: Value = serde_json::from_str(first).expect("the answer is JSON");
    let rows = answer["response"]["response"]["commands"].as_array();
    rows.expect("the answer's command rows").clone()
}

fn context_records() -> Vec<Value> {
    let records = USAGE_CONTEXT.lines().map(|line| {
        let record: Value = serde_json::from_str(line).expect("a JSON record");
        record
    });
    let local = records.filter(|record| record["subtype"] == json!("local_command"));
    local.collect()
}

fn assistant_text(message: &str, text: &str) -> Value {
    json!({"type": "assistant", "message": {"id": message, "role": "assistant",
        "content": [{"type": "text", "text": text}]}})
}

fn text_of(delta: &ChatDelta) -> Option<&str> {
    match delta {
        ChatDelta::ItemAdded {
            item: Item::Text { markdown, .. },
            ..
        }
        | ChatDelta::ItemReplaced {
            item: Item::Text { markdown, .. },
            ..
        } => Some(markdown),
        _ => None,
    }
}

type Heard = Arc<Mutex<Vec<(String, ChatDelta)>>>;

fn heard_by_session(h: &Harness) -> Heard {
    let heard: Heard = Arc::default();
    let sink = heard.clone();
    h.bridge
        .subscribe_chat_sessions(Box::new(move |session: &str, delta: &ChatDelta| {
            sink.lock()
                .unwrap()
                .push((session.to_owned(), delta.clone()));
        }));
    heard
}

fn heard_text(heard: &Heard, session: &str, text: &str) -> bool {
    let heard = heard.lock().unwrap();
    heard
        .iter()
        .any(|(id, delta)| id == session && text_of(delta) == Some(text))
}

fn say(h: &Harness, s: &Sess, message: &str, text: &str) {
    h.working(s);
    h.record(s, assistant_text(message, text));
}

#[test]
fn concurrent_chats_only_in_hosted_mode() {
    let hosted = rooms(4);
    let (first, second) = (hosted.idle(Authoring), hosted.idle(Authoring));
    assert_ne!(first.id, second.id);
    hosted.wait_state(&first, SessionState::Idle);
    hosted.wait_state(&second, SessionState::Idle);

    let solo = Harness::ready(|_| {});
    solo.idle(Authoring);
    let refused = solo
        .bridge
        .start_session(solo.request(Authoring, OPENING, false));
    match refused {
        Err(error @ BridgeError::Busy(_)) => assert_eq!(error.to_string(), "a chat is running"),
        other => panic!("a second chat started on a solo bridge: {other:?}"),
    }
}

#[test]
fn the_turn_cap_counts_turns_not_chats() {
    let h = rooms(1);
    let (a, b, c) = (h.idle(Authoring), h.idle(Authoring), h.idle(Authoring));
    assert_free(&h);

    send(&h, &a, "A");
    wait_until("A pasted", || h.sent(&a) == ["A"]);
    confirm(&h, &a, "A");
    send(&h, &b, "B");
    wait_until("B waits", || waiting(&h) == [b.id.clone()]);
    assert_eq!(running(&h), std::slice::from_ref(&a.id));
    settle();
    assert!(h.sent(&b).is_empty(), "B was pasted without a slot");

    stop(&h, &a);
    wait_until("B pasted", || h.sent(&b) == ["B"]);
    assert_eq!(running(&h), std::slice::from_ref(&b.id));
    confirm(&h, &b, "B");

    let d = h.start(Authoring);
    h.spool(&d, "SessionStart", json!({"source": "startup"}));
    wait_until("D waits", || waiting(&h) == [d.id.clone()]);
    settle();
    assert!(h.host.delivered(&d.socket).is_empty(), "D opened unslotted");
    stop(&h, &b);
    wait_until("D's opening", || h.host.delivered(&d.socket) == [OPENING]);
    assert_eq!(running(&h), std::slice::from_ref(&d.id));
    for slots in [running(&h), waiting(&h)] {
        assert!(!slots.contains(&c.id), "idle C held a slot: {slots:?}");
    }
}

#[test]
fn a_stopped_waiting_message_is_never_pasted() {
    let h = rooms(1);
    let (a, b) = (h.idle(Authoring), h.idle(Authoring));
    assert_free(&h);
    send(&h, &a, "A");
    wait_until("A pasted", || h.sent(&a) == ["A"]);
    confirm(&h, &a, "A");
    let queued = send(&h, &b, "B");
    wait_until("B waits", || waiting(&h) == [b.id.clone()]);

    h.bridge.withdraw(&b.id, &queued).unwrap();
    assert!(waiting(&h).is_empty(), "{:?}", waiting(&h));
    stop(&h, &a);
    assert_free(&h);
    settle();
    settle();
    assert!(h.sent(&b).is_empty(), "the withdrawn message was pasted");
    assert!(running(&h).is_empty(), "{:?}", running(&h));

    let table = CommandTable::from_initialize(&initialize_rows(), 1);
    *h.bridge.command_cell(&a.id).unwrap().write().unwrap() = Arc::new(table);
    send(&h, &a, "/context");
    wait_until("/context pasted", || h.sent(&a) == ["A", "/context"]);
    assert_eq!(
        running(&h),
        std::slice::from_ref(&a.id),
        "a local command takes a slot"
    );
    for record in context_records() {
        h.record(&a, record);
    }
    wait_until("the slot is freed", || running(&h).is_empty());
}

#[test]
fn every_room_session_publishes_with_its_id() {
    let h = rooms(2);
    let (a, b) = (h.idle(Authoring), h.idle(Authoring));
    let heard = heard_by_session(&h);
    say(&h, &a, "m-a", "alpha text");
    say(&h, &b, "m-b", "beta text");
    wait_until("both items", || {
        heard_text(&heard, &a.id, "alpha text") && heard_text(&heard, &b.id, "beta text")
    });
    assert!(!heard_text(&heard, &a.id, "beta text"));
    assert!(!heard_text(&heard, &b.id, "alpha text"));

    let snapshot = h.bridge.chat_snapshot_of(&a.id).expect("A's snapshot");
    let items = snapshot.turns.iter().flat_map(|turn| &turn.items);
    let texts: Vec<&str> = items
        .filter_map(|item| match item {
            Item::Text { markdown, .. } => Some(markdown.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["alpha text"]);
    a_solo_chat_listener_hears_only_the_chat_session();
}

fn a_solo_chat_listener_hears_only_the_chat_session() {
    let h = Harness::ready(|_| {});
    let chat = h.idle(Authoring);
    let summary = h.start(Summary);
    h.spool(&summary, "SessionStart", json!({"source": "startup"}));
    wait_until("the summary opening", || {
        h.host.delivered(&summary.socket) == [OPENING]
    });
    say(&h, &summary, "m-s", "summary text");
    say(&h, &chat, "m-c", "chat text");
    wait_until("the chat item", || {
        let deltas = h.deltas.lock().unwrap();
        deltas
            .iter()
            .any(|delta| text_of(delta) == Some("chat text"))
    });
    settle();
    let deltas = h.deltas.lock().unwrap();
    let leaked = deltas
        .iter()
        .any(|delta| text_of(delta) == Some("summary text"));
    assert!(!leaked, "a solo chat listener heard a summary session");
}
