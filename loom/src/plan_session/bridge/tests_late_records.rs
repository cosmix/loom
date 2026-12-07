//! A turn's last records reach the transcript after its Stop hook: the bridge reads them after
//! it ended the turn, and they still join that turn, never the next prompt's.

use std::io::Write;

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Value};

use super::fake_host::*;
use super::{BridgeEvent, EndCause, EndOutcome};
use crate::plan_session::kind::SessionKind::Authoring;
use crate::plan_session::model::{Item, SessionState, Turn};

/// Append `record` stamped `at`, as Claude Code writes a record it created earlier.
fn record_at(s: &Sess, record: Value, at: DateTime<Utc>) {
    let mut line: Value = serde_json::from_str(&record_line(record, &s.id)).unwrap();
    line["timestamp"] = json!(at.to_rfc3339_opts(SecondsFormat::Millis, true));
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&s.transcript)
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

fn prompt(h: &Harness, s: &Sess, text: &str) {
    h.spool(s, "UserPromptSubmit", json!({"prompt": text}));
    h.wait_state(s, SessionState::Working);
    h.record(
        s,
        json!({"type": "user", "origin": {"kind": "human"},
            "message": {"role": "user", "content": text}}),
    );
}

/// The thinking and text records of one answer, both stamped `at`.
fn answer(s: &Sess, message: &str, words: &str, at: DateTime<Utc>) {
    for block in [
        json!({"type": "thinking"}),
        json!({"type": "text", "text": words}),
    ] {
        let record = json!({"type": "assistant", "message": {"id": message,
            "role": "assistant", "content": [block]}});
        record_at(s, record, at);
    }
}

fn ended_turns(h: &Harness, s: &Sess) -> usize {
    h.count_events(|event| matches!(event, BridgeEvent::TurnEnded { id, .. } if id == &s.id))
}

/// The turn holding the user item `text`, as kinds of its items in order; none before it.
fn kinds_of(h: &Harness, s: &Sess, text: &str) -> Vec<&'static str> {
    let turns = h.bridge.chat_snapshot_of(&s.id).unwrap().turns;
    let asked = |turn: &Turn| {
        turn.items
            .iter()
            .any(|item| matches!(item, Item::User { text: t, .. } if t == text))
    };
    let Some(turn) = turns.into_iter().find(asked) else {
        return Vec::new();
    };
    turn.items
        .iter()
        .map(|item| match item {
            Item::User { .. } => "user",
            Item::Thinking { .. } => "thinking",
            Item::Text { .. } => "text",
            _ => "other",
        })
        .collect()
}

#[test]
fn an_answer_flushed_after_its_stop_stays_out_of_the_next_question() {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(1);
    let s = h.idle(Authoring);
    let ended = ended_turns(&h, &s);
    prompt(&h, &s, "first question");
    let answered_at = Utc::now();
    h.spool(&s, "Stop", json!({}));
    h.wait_state(&s, SessionState::Idle);
    wait_until("the first turn ended", || ended_turns(&h, &s) == ended + 1);
    answer(&s, "msg-first", "first answer", answered_at);
    wait_until("the late answer", || {
        kinds_of(&h, &s, "first question") == ["user", "thinking", "text"]
    });

    prompt(&h, &s, "second question");
    answer(&s, "msg-second", "second answer", Utc::now());
    h.spool(&s, "Stop", json!({}));
    wait_until("the second turn ended", || ended_turns(&h, &s) == ended + 2);
    wait_until("the second answer", || {
        kinds_of(&h, &s, "second question") == ["user", "thinking", "text"]
    });
    assert_eq!(
        kinds_of(&h, &s, "first question"),
        ["user", "thinking", "text"]
    );
    assert!(h.bridge.turn_slots().running.is_empty(), "no slot leaks");
}

#[test]
fn a_late_answer_read_after_the_next_prompt_still_joins_its_turn() {
    let h = Harness::ready(|_| {});
    let s = h.idle(Authoring);
    let ended = ended_turns(&h, &s);
    prompt(&h, &s, "first question");
    let answered_at = Utc::now();
    h.spool(&s, "Stop", json!({}));
    wait_until("the first turn ended", || ended_turns(&h, &s) == ended + 1);
    h.spool(&s, "UserPromptSubmit", json!({"prompt": "second question"}));
    h.wait_state(&s, SessionState::Working);
    answer(&s, "msg-first", "first answer", answered_at);
    wait_until("the late answer", || {
        kinds_of(&h, &s, "first question") == ["user", "thinking", "text"]
    });
    h.record(
        &s,
        json!({"type": "user", "origin": {"kind": "human"},
            "message": {"role": "user", "content": "second question"}}),
    );
    wait_until("the second prompt", || {
        kinds_of(&h, &s, "second question") == ["user"]
    });
}

const DONE: &str = "Written.\n\n```loom-done\n{\"decisions\":[],\"questions\":[]}\n```";

fn stop_after_first_question(h: &Harness, s: &Sess) -> DateTime<Utc> {
    let ended = ended_turns(h, s);
    prompt(h, s, "first question");
    let answered_at = Utc::now();
    h.spool(s, "Stop", json!({}));
    wait_until("the first turn ended", || ended_turns(h, s) == ended + 1);
    answered_at
}

#[test]
fn a_done_fence_read_after_the_stop_ends_the_chat_once() {
    let h = Harness::ready(|_| {});
    let s = h.idle(Authoring);
    let answered_at = stop_after_first_question(&h, &s);
    assert_eq!(h.ended(&s.id), None, "no text yet");
    answer(&s, "msg-first", DONE, answered_at);
    wait_until("the agent end", || {
        h.bridge.lock().sessions.get(&s.id).is_none_or(|session| {
            matches!(&session.flow.ending.plan, Some(plan) if plan.cause == EndCause::Agent)
        })
    });
    wait_until("the close", || h.ended(&s.id) == Some(EndOutcome::Closed));
}

#[test]
fn a_late_done_fence_does_not_end_the_chat_under_a_newer_prompt() {
    let h = Harness::ready(|_| {});
    let s = h.idle(Authoring);
    let answered_at = stop_after_first_question(&h, &s);
    h.spool(&s, "UserPromptSubmit", json!({"prompt": "second question"}));
    h.wait_state(&s, SessionState::Working);
    answer(&s, "msg-first", DONE, answered_at);
    wait_until("the late answer", || {
        kinds_of(&h, &s, "first question") == ["user", "thinking", "text"]
    });
    settle();
    assert_eq!(h.ended(&s.id), None);
    assert!(h.bridge.lock().sessions[&s.id].flow.ending.plan.is_none());
}
