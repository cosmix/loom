//! Turn usage: `usage_update` snapshots journaled as they arrive, and the
//! answer adding only what the snapshots did not.

use serde_json::{json, Value};

use super::test_support::*;
use super::*;

fn snapshot(input: u64, output: u64) -> Input {
    update(json!({
        "sessionUpdate": "usage_update",
        "size": 1048576,
        "used": input,
        "_meta": { "antigravity": { "turnUsage": {
            "cachedReadTokens": input * 2, "cachedWriteTokens": 0,
            "inputTokens": input, "outputTokens": output,
            "thoughtTokens": output / 2, "totalTokens": input * 3 + output,
        }}},
    }))
}

fn answer(input: u64, output: u64) -> Value {
    json!({ "stopReason": "end_turn", "usage": {
        "cachedReadTokens": input * 2, "cachedWriteTokens": 0,
        "inputTokens": input, "outputTokens": output,
        "thoughtTokens": output / 2, "totalTokens": input * 3 + output,
    }})
}

/// Every `Usage` of `turn` as (input, cache_read, output, thought).
fn usages(actions: &[Action], turn: &str) -> Vec<(u64, u64, u64, u64)> {
    persisted(actions)
        .into_iter()
        .filter_map(|event| match event {
            NativeEvent::Usage {
                turn_id,
                input,
                cache_read,
                output,
                thought,
                ..
            } if turn_id == turn => Some((input, cache_read, output, thought)),
            _ => None,
        })
        .collect()
}

fn sum(rows: &[(u64, u64, u64, u64)]) -> (u64, u64, u64, u64) {
    rows.iter().fold((0, 0, 0, 0), |a, b| {
        (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3)
    })
}

#[test]
fn snapshots_then_answer_sum_to_the_answer() {
    let (mut machine, _) = running();
    let mut all = machine.step(snapshot(10, 4));
    all.extend(machine.step(snapshot(30, 8)));
    all.extend(machine.step(ok(TASK_PROMPT, answer(50, 20))));
    let rows = usages(&all, "p4");
    assert_eq!(rows.len(), 3);
    assert_eq!(sum(&rows), (50, 100, 20, 10));
}

#[test]
fn answer_only_is_one_usage_equal_to_the_answer() {
    let (mut machine, _) = running();
    let all = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(usages(&all, "p4"), vec![(10, 3, 5, 2)]);
}

#[test]
fn last_snapshot_equal_to_the_answer_adds_no_remainder() {
    let (mut machine, _) = running();
    let mut all = machine.step(snapshot(10, 4));
    all.extend(machine.step(snapshot(50, 20)));
    all.extend(machine.step(ok(TASK_PROMPT, answer(50, 20))));
    let rows = usages(&all, "p4");
    assert_eq!(rows.len(), 2);
    assert_eq!(sum(&rows), (50, 100, 20, 10));
}

#[test]
fn repeated_snapshot_adds_nothing() {
    let (mut machine, _) = running();
    let mut all = machine.step(snapshot(10, 4));
    all.extend(machine.step(snapshot(10, 4)));
    assert_eq!(usages(&all, "p4").len(), 1);
}

#[test]
fn cancelled_turn_without_answer_usage_keeps_the_last_snapshot() {
    let (mut machine, _) = running();
    let mut all = machine.step(snapshot(10, 4));
    all.extend(machine.step(snapshot(30, 8)));
    all.extend(machine.step(Input::Cancel {
        reason: "stop".into(),
    }));
    all.extend(machine.step(ok(TASK_PROMPT, stopped("cancelled"))));
    assert_eq!(sum(&usages(&all, "p4")), (30, 60, 8, 4));
}

#[test]
fn deadline_with_snapshots_and_no_answer_keeps_the_last_snapshot() {
    let (mut machine, _) = running();
    let mut all = machine.step(snapshot(30, 8));
    all.extend(machine.step(Input::Deadline));
    all.extend(machine.step(Input::HandoffElapsed));
    assert_eq!(sum(&usages(&all, "p4")), (30, 60, 8, 4));
}

#[test]
fn updates_without_turn_usage_or_for_another_session_persist_nothing() {
    let (mut machine, _) = running();
    let bare = update(json!({ "sessionUpdate": "usage_update", "size": 1, "used": 1 }));
    let other = Input::Frame(Incoming::Notification {
        method: "session/update".into(),
        params: json!({ "sessionId": "other", "update": {
            "sessionUpdate": "usage_update",
            "_meta": { "antigravity": { "turnUsage": { "inputTokens": 9 }}},
        }}),
    });
    assert!(machine.step(bare).is_empty());
    assert!(machine.step(other).is_empty());
}

#[test]
fn a_second_turn_starts_its_own_accounting() {
    let (mut machine, _) = running();
    machine.step(next_turn("m1", "again"));
    let mut first = machine.step(snapshot(50, 20));
    first.extend(machine.step(ok(TASK_PROMPT, answer(50, 20))));
    assert_eq!(sum(&usages(&first, "p4")), (50, 100, 20, 10));
    assert_eq!(prompt_ids(&first), vec![5]);
    let mut all = machine.step(snapshot(5, 2));
    all.extend(machine.step(ok(5, answer(8, 3))));
    assert_eq!(sum(&usages(&all, "p5")), (8, 16, 3, 1));
}
