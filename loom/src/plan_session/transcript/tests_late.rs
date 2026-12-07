//! Records the bridge reads after the hook that ended their turn: they join the turn the
//! transcript puts them in, and a prompt always starts its own turn.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{json, Value};

use super::tests::{at, mapper, text, user};
use super::Mapper;
use crate::plan_session::model::{Item, Turn};

fn ms(millis: i64) -> DateTime<Utc> {
    at(0) + Duration::milliseconds(millis)
}

fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn ingest(mapper: &mut Mapper, record: Value) {
    mapper.ingest_main(&record.to_string());
}

fn prompt(mapper: &mut Mapper, uuid: &str, millis: i64, text: &str) {
    let record = json!({"type": "user", "uuid": uuid, "timestamp": stamp(ms(millis)),
        "origin": {"kind": "human"}, "message": {"role": "user", "content": text}});
    ingest(mapper, record);
}

/// One assistant record of message `message` holding one block.
fn reply(mapper: &mut Mapper, uuid: &str, millis: i64, message: &str, block: Value) {
    let record = json!({"type": "assistant", "uuid": uuid, "timestamp": stamp(ms(millis)),
        "message": {"id": message, "role": "assistant", "content": [block],
            "usage": {"input_tokens": 1, "output_tokens": 1}}});
    ingest(mapper, record);
}

fn answer(mapper: &mut Mapper, prefix: &str, think_ms: i64, text_ms: i64, words: &str) {
    let message = format!("msg-{prefix}");
    let thinking = json!({"type": "thinking", "thinking": "..."});
    reply(
        mapper,
        &format!("{prefix}-think"),
        think_ms,
        &message,
        thinking,
    );
    let block = json!({"type": "text", "text": words});
    reply(mapper, &format!("{prefix}-text"), text_ms, &message, block);
}

fn ids(turn: &Turn) -> Vec<&str> {
    turn.items.iter().map(super::records::item_id).collect()
}

fn thinking_id(id: &str) -> Item {
    let duration_ms = None;
    Item::Thinking {
        id: id.to_owned(),
        duration_ms,
    }
}

/// The hosted room's two questions: A's answer is read after A's Stop and before B's prompt.
#[test]
fn an_answer_read_after_its_stop_stays_in_its_own_turn() {
    let mut mapper = mapper();
    let (first, _) = mapper.begin_turn(ms(2_580));
    prompt(&mut mapper, "a", 2_990, "first question");
    mapper.end_turn(Some(ms(12_300)));
    answer(&mut mapper, "a", 5_750, 12_253, "first answer");
    assert_eq!(mapper.open_turn(), None, "a late record opens no turn");

    let (second, _) = mapper.begin_turn(ms(45_500));
    assert_ne!(first, second);
    prompt(&mut mapper, "b", 45_510, "second question");
    answer(&mut mapper, "b", 46_000, 50_000, "second answer");
    mapper.end_turn(Some(ms(55_000)));

    let [a, b] = mapper.turns() else {
        panic!("two turns: {:?}", mapper.turns());
    };
    assert_eq!(ids(a), ["u-a", "a-a-think-0", "a-a-text-0"]);
    assert_eq!(a.items[2], text("a-a-text-0", "first answer"));
    assert_eq!(ids(b), ["u-b", "a-b-think-0", "a-b-text-0"]);
    assert_eq!(b.items[0], user("u-b", "second question", None));
    assert_eq!(
        b.started_at,
        stamp(ms(45_500)),
        "B starts at its own prompt"
    );
    assert_eq!(a.tokens.output, 1, "A counts its own message once");
    assert!(!a.open && !b.open);
}

#[test]
fn a_single_turns_records_after_its_stop_join_it() {
    let mut mapper = mapper();
    let (turn, _) = mapper.begin_turn(ms(0));
    prompt(&mut mapper, "a", 10, "question");
    mapper.end_turn(Some(ms(5_000)));
    answer(&mut mapper, "a", 1_000, 4_990, "answer");
    let [only] = mapper.turns() else {
        panic!("one turn: {:?}", mapper.turns());
    };
    assert_eq!(only.id, turn);
    assert_eq!(ids(only), ["u-a", "a-a-think-0", "a-a-text-0"]);
    assert!(!only.open);
}

#[test]
fn records_read_after_the_next_prompt_opened_still_join_their_turn() {
    let mut mapper = mapper();
    mapper.begin_turn(ms(0));
    prompt(&mut mapper, "a", 10, "first");
    mapper.end_turn(Some(ms(5_000)));
    let (second, _) = mapper.begin_turn(ms(9_000));
    answer(&mut mapper, "a", 1_000, 4_990, "late answer");
    assert_eq!(mapper.open_turn(), Some(second.as_str()));
    prompt(&mut mapper, "b", 9_010, "second");
    answer(&mut mapper, "b", 9_500, 9_900, "second answer");

    let [a, b] = mapper.turns() else {
        panic!("two turns: {:?}", mapper.turns());
    };
    assert_eq!(ids(a), ["u-a", "a-a-think-0", "a-a-text-0"]);
    assert_eq!(ids(b), ["u-b", "a-b-think-0", "a-b-text-0"]);
    assert!(b.open);
}

/// Work Claude Code starts itself after a Stop has no prompt record: its records are newer
/// than the last turn's end, so they open a turn of their own, which the bridge adopts.
#[test]
fn records_after_the_stop_with_no_prompt_open_an_implicit_turn() {
    let mut mapper = mapper();
    mapper.begin_turn(ms(0));
    prompt(&mut mapper, "a", 10, "first");
    answer(&mut mapper, "a", 100, 200, "first answer");
    mapper.end_turn(Some(ms(300)));
    answer(&mut mapper, "self", 8_000, 8_100, "on my own");
    assert_eq!(mapper.open_turn(), Some("t2"));
    let (adopted, deltas) = mapper.begin_turn(ms(8_000));
    assert_eq!((adopted.as_str(), deltas.len()), ("t2", 0));
    assert_eq!(ids(&mapper.turns()[1]), ["a-self-think-0", "a-self-text-0"]);
    assert_eq!(mapper.turns()[0].items.len(), 3);
}

/// A transcript read from a resumed session starts mid-turn: those records open an implicit
/// turn, and the next delivered prompt starts its own instead of adopting them.
#[test]
fn a_prompt_never_adopts_a_resumed_sessions_older_records() {
    let mut mapper = mapper();
    answer(&mut mapper, "old", 1_000, 2_000, "from before the resume");
    assert_eq!(mapper.open_turn(), Some("t1"));
    let (turn, _) = mapper.begin_turn(ms(30_000));
    assert_eq!(turn, "t2");
    prompt(&mut mapper, "b", 30_010, "new question");
    answer(&mut mapper, "b", 30_100, 30_200, "new answer");

    let [old, new] = mapper.turns() else {
        panic!("two turns: {:?}", mapper.turns());
    };
    assert!(!old.open);
    assert_eq!(ids(old), ["a-old-think-0", "a-old-text-0"]);
    assert_eq!(ids(new), ["u-b", "a-b-think-0", "a-b-text-0"]);
    assert_eq!(new.started_at, stamp(ms(30_000)));
}

/// The prompt's own record can be read before its hook: that implicit turn is adopted.
#[test]
fn a_prompt_adopts_the_turn_its_own_record_opened() {
    let mut mapper = mapper();
    prompt(&mut mapper, "a", 990, "record first");
    reply(
        &mut mapper,
        "a-think",
        1_100,
        "msg-a",
        json!({"type": "thinking"}),
    );
    let (turn, deltas) = mapper.begin_turn(ms(1_000));
    assert_eq!((turn.as_str(), deltas.len()), ("t1", 0));
    assert_eq!(mapper.turns()[0].items[1], thinking_id("a-a-think-0"));
}

/// A task notification read inside an open turn belongs to it: A's answer, read after A's Stop,
/// still joins A instead of opening an implicit turn nobody announces.
#[test]
fn a_notification_inside_an_open_turn_keeps_the_turn_for_its_late_answer() {
    let mut mapper = mapper();
    mapper.begin_turn(ms(0));
    prompt(&mut mapper, "a", 10, "question");
    let notified = json!({"type": "user", "uuid": "n", "timestamp": stamp(ms(100)),
        "origin": {"kind": "task-notification"},
        "message": {"role": "user", "content": "<task-notification>\n<status>completed</status>\n</task-notification>"}});
    ingest(&mut mapper, notified);
    mapper.end_turn(Some(ms(5_000)));
    answer(&mut mapper, "a", 1_000, 4_990, "answer");
    assert_eq!(mapper.open_turn(), None, "the late answer opens no turn");
    let [only] = mapper.turns() else {
        panic!("one turn: {:?}", mapper.turns());
    };
    assert!(ids(only).contains(&"a-a-text-0"), "{:?}", ids(only));
}
