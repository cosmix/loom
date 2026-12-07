//! Claude Code can write a turn's answer after its Stop hook ran. The stored turn of each
//! question holds that question's items only, the answer included, once it is read.

use std::io::Write;

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Value};

use super::super::{records::*, test_host::until};
use super::harness::{Fixture, Tab};
use super::{post, room};

fn record(f: &Fixture, session: &str, mut line: Value, at: DateTime<Utc>) {
    line["uuid"] = json!(uuid::Uuid::new_v4().to_string());
    line["timestamp"] = json!(at.to_rfc3339_opts(SecondsFormat::Millis, true));
    let path = f.ctx.root().join(format!("{session}.jsonl"));
    let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    writeln!(file, "{line}").unwrap();
}

fn asked(f: &Fixture, session: &str, paste: &str) {
    let line = json!({"type": "user", "origin": {"kind": "human"},
        "message": {"role": "user", "content": paste}});
    record(f, session, line, Utc::now());
}

fn answer(f: &Fixture, session: &str, message: &str, words: &str, at: DateTime<Utc>) {
    for block in [
        json!({"type": "thinking"}),
        json!({"type": "text", "text": words}),
    ] {
        let line = json!({"type": "assistant", "message": {"id": message,
            "role": "assistant", "content": [block]}});
        record(f, session, line, at);
    }
}

/// The paste the session received for the room message holding `needle`.
fn paste(f: &Fixture, needle: &str) -> String {
    let mut found = None;
    until(|| {
        found = f
            .host
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|t| t.contains(needle))
            .cloned();
        found.is_some()
    });
    found.unwrap()
}

/// The stored turns of `chat`, as item types in order, with their start and end.
fn stored(f: &Fixture, chat: &str) -> Vec<(Vec<String>, TurnRow)> {
    let rows = f.store.read(|db| turns(db, chat)).unwrap();
    let kinds = |row: &TurnRow| {
        let items: Vec<Value> = serde_json::from_str(&row.items_json).unwrap();
        let kind = |item: &Value| item["type"].as_str().unwrap_or_default().to_owned();
        items.iter().map(kind).collect()
    };
    rows.into_iter().map(|row| (kinds(&row), row)).collect()
}

fn finished(f: &Fixture, chat: &str, count: usize) -> bool {
    let rows = stored(f, chat);
    rows.len() == count && rows.iter().all(|(_, row)| row.ended_at.is_some())
}

#[test]
#[serial_test::serial]
fn test_each_stored_turn_holds_its_own_answer_when_records_trail_the_stop() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "r1");
    f.role("ada", "editor");
    let tab = Tab::new(&f.ctx, "ada");
    tab.open(&f.ctx, "r1");
    let session = f.working(&tab, "r1");
    asked(&f, &session, &paste(&f, "@claude r1"));
    let answered_at = Utc::now();
    f.event(&session, "Stop", json!({}));
    until(|| finished(&f, "r1", 1));
    answer(&f, &session, "msg-first", "first answer", answered_at);
    until(|| stored(&f, "r1")[0].0 == ["user", "thinking", "text"]);
    let last = f.store.read(|db| chat(db, "r1")).unwrap().unwrap();
    assert_eq!(last.last_message_at, stored(&f, "r1")[0].1.ended_at);

    tab.send(&f.ctx, post(Some("r1"), "second", "second question", true));
    let second = paste(&f, "second question");
    f.event(&session, "UserPromptSubmit", json!({"prompt": second}));
    asked(&f, &session, &second);
    answer(&f, &session, "msg-second", "second answer", Utc::now());
    f.event(&session, "Stop", json!({}));
    until(|| finished(&f, "r1", 2));
    until(|| stored(&f, "r1")[1].0 == ["user", "thinking", "text"]);

    let rows = stored(&f, "r1");
    assert_eq!(rows[0].0, ["user", "thinking", "text"]);
    let (first, second) = (&rows[0].1, &rows[1].1);
    assert!(first.items_json.contains("first answer"));
    assert!(!second.items_json.contains("first answer"));
    let time = |text: &str| DateTime::parse_from_rfc3339(text).unwrap();
    let first_end = time(first.ended_at.as_deref().unwrap());
    assert!(time(&first.started_at) <= first_end);
    assert!(
        time(&second.started_at) >= first_end,
        "the second turn starts at its own prompt: {} < {first_end}",
        second.started_at
    );
    assert_ne!(first.message, second.message);
}

#[test]
#[serial_test::serial]
fn test_list_row_shows_the_answer_that_arrived_after_the_stop() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "r1");
    f.role("ada", "editor");
    let tab = Tab::new(&f.ctx, "ada");
    tab.open(&f.ctx, "r1");
    let session = f.working(&tab, "r1");
    asked(&f, &session, &paste(&f, "@claude r1"));
    // The answer is stamped inside the turn, though the records are written after its Stop.
    let answered_at = Utc::now();
    f.event(&session, "Stop", json!({}));
    until(|| finished(&f, "r1", 1));
    answer(
        &f,
        &session,
        "msg-first",
        "the **late** answer",
        answered_at,
    );
    // The list is pushed again when the late items are stored; no list command is sent.
    let list = tab.frame(|frame| {
        frame["room"] == "list" && frame["chats"][0]["last_message"]["by_claude"] == true
    });
    let said = &list["chats"][0]["last_message"];
    assert_eq!(said["excerpt"], "the late answer");
    assert_eq!(said["author"], Value::Null);
}

/// An API error Claude Code writes after the Stop ends the turn as failed, as one read before it.
#[test]
#[serial_test::serial]
fn test_an_api_error_read_after_the_stop_fails_the_finished_turn() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "r1");
    f.role("ada", "editor");
    let tab = Tab::new(&f.ctx, "ada");
    tab.open(&f.ctx, "r1");
    let session = f.working(&tab, "r1");
    asked(&f, &session, &paste(&f, "@claude r1"));
    let failed_at = Utc::now();
    f.event(&session, "Stop", json!({}));
    until(|| finished(&f, "r1", 1));
    assert_eq!(stored(&f, "r1")[0].1.outcome, TurnOutcome::Finished);

    let line = json!({"type": "system", "subtype": "informational", "level": "error",
        "content": "API Error: 529 Overloaded"});
    record(&f, &session, line, failed_at);
    until(|| stored(&f, "r1")[0].0.contains(&"notice".to_owned()));
    until(|| stored(&f, "r1")[0].1.outcome == TurnOutcome::Failed);
    assert!(stored(&f, "r1")[0].1.items_json.contains("Overloaded"));
}
