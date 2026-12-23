use super::*;
use crate::tokens::tests_fixture::codex_count;
use serde_json::json;

const START: i64 = 1_788_523_200;

fn at(millis: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(START * 1000 + millis).unwrap()
}

/// A Codex agent that read `rows` with the cutoff `not_before`.
fn read(not_before: Option<DateTime<Utc>>, rows: &[String]) -> AgentState {
    let mut agent = AgentState::new(AgentKind::Codex, "/t/rollout.jsonl");
    agent.not_before = not_before;
    rows.iter().for_each(|row| agent.ingest(row));
    agent
}

/// A `token_count` row of `input` cumulative tokens stamped `millis` after
/// [`START`], at the milliseconds a rollout stamps.
fn row(millis: i64, input: u64) -> String {
    let mut line: serde_json::Value =
        serde_json::from_str(&codex_count(START, [input, 0, 0])).unwrap();
    line["timestamp"] = json!(at(millis).to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    line.to_string()
}

/// Two replayed rows, then two of the child's own.
// constructed from the cumulative form of `total_token_usage`, 2026-12-20; not observed
fn replay_then_own() -> Vec<String> {
    vec![
        row(-60_000, 1000),
        row(-30_000, 1500),
        row(5_000, 1600),
        row(10_000, 1700),
    ]
}

#[test]
fn replayed_rows_set_the_baseline() {
    let agent = read(Some(at(0)), &replay_then_own());
    assert_eq!(agent.total.input, 200);
    assert_eq!(agent.replayed_rows, 2);
    assert_eq!(agent.first_seen, Some(START + 5));
}

#[test]
fn without_not_before_nothing_changes() {
    let agent = read(None, &replay_then_own());
    assert_eq!(agent.total.input, 1700);
    assert_eq!(agent.replayed_rows, 0);
}

#[test]
fn a_replay_in_the_same_second_is_not_counted() {
    // constructed from the cumulative form of `total_token_usage`, 2026-12-20; not observed
    let agent = read(Some(at(900)), &[row(100, 1500), row(5_000, 1600)]);
    assert_eq!(agent.total.input, 100);
}

#[test]
fn a_row_stamped_at_the_start_counts() {
    let agent = read(Some(at(900)), &[row(900, 40)]);
    assert_eq!(agent.total.input, 40);
}

#[test]
fn a_restart_keeps_the_baseline() {
    let rows = replay_then_own();
    let mut agent = read(Some(at(0)), &rows);
    let before = agent.total;
    agent.restart("/t/rollout.jsonl", 7);
    assert_eq!(agent.not_before, Some(at(0)));
    assert_eq!((agent.total.input, agent.replayed_rows), (0, 0));
    rows.iter().for_each(|row| agent.ingest(row));
    assert_eq!(agent.total, before);
    assert_eq!(agent.replayed_rows, 2);
}

#[test]
fn a_forked_child_starts_at_zero() {
    // shape of Codex 0.179.0, values constructed
    let stamp = at(-1).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let own = json!({"timestamp": stamp, "type": "session_meta", "payload": {
        "id": "thread-a-c", "session_id": "thread-a", "parent_thread_id": "thread-a",
        "forked_from_id": "thread-a", "subagent_history_start_ordinal": 3}});
    let parent = json!({"timestamp": stamp, "type": "session_meta", "payload": {
        "id": "thread-a", "session_id": "thread-a"}});
    let history = json!({"timestamp": stamp, "type": "response_item", "payload": {
        "type": "message", "role": "user"}});
    let rows = [
        own.to_string(),
        parent.to_string(),
        history.to_string(),
        row(4_000, 300),
        row(9_000, 450),
    ];
    let agent = read(Some(at(0)), &rows);
    assert_eq!(agent.total.input, 450);
    assert_eq!((agent.replayed_rows, agent.unreadable), (0, 0));
}
