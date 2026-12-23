//! Contracts of stage native-subagents; written by its contract writer.

use serde_json::{json, Value};

use super::test_support::*;
use super::*;

const FIRST: &str = "sess_child_1";
const SECOND: &str = "sess_child_2";
const THIRD: &str = "sess_child_3";

/// One `Usage` as (child, input, cache_read, cache_write, output, thought).
type Row = (Option<String>, u64, u64, u64, u64, u64);

fn on_session(session: &str, update: Value) -> Input {
    Input::Frame(Incoming::Notification {
        method: "session/update".into(),
        params: json!({ "sessionId": session, "update": update }),
    })
}

// constructed from the ACP RFD "subagents", 2026-12-20; not observed
fn subagent(outer: &str, child: &str, title: Option<Value>) -> Input {
    let mut body = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": child,
        "state": { "state": "running" },
    });
    if let Some(title) = title {
        body["title"] = title;
    }
    on_session(outer, body)
}

// constructed from the ACP RFD "token-usage", 2026-12-20; not observed
fn token_usage(session: &str, usage: Value) -> Input {
    on_session(
        session,
        json!({ "sessionUpdate": "token_usage", "usage": usage }),
    )
}

/// The per-call form of a call without cache reads or writes.
fn plain_call(input: u64, output: u64) -> Input {
    token_usage(
        SESSION,
        json!({
            "totalTokens": input + output, "inputTokens": input, "outputTokens": output,
            "cachedReadTokens": 0, "cachedWriteTokens": null,
        }),
    )
}

/// The turn's cumulative figure, as `usage_update` and the answer state it.
fn cumulative(input: u64, output: u64) -> Value {
    json!({
        "cachedReadTokens": 0, "cachedWriteTokens": 0, "inputTokens": input,
        "outputTokens": output, "thoughtTokens": 0, "totalTokens": input + output,
    })
}

fn snapshot(input: u64, output: u64) -> Input {
    update(json!({
        "sessionUpdate": "usage_update",
        "size": 1048576,
        "used": input,
        "_meta": { "antigravity": { "turnUsage": cumulative(input, output) } },
    }))
}

fn child_event(id: &str, title: Option<&str>, parent: Option<&str>) -> NativeEvent {
    NativeEvent::Child {
        id: id.into(),
        title: title.map(str::to_owned),
        parent: parent.map(str::to_owned),
        live: true,
    }
}

/// Every `Usage` of the task prompt's turn.
fn rows(actions: &[Action]) -> Vec<Row> {
    persisted(actions)
        .into_iter()
        .filter_map(|event| match event {
            NativeEvent::Usage {
                turn_id,
                input,
                cache_read,
                cache_write,
                output,
                thought,
                child,
                ..
            } if turn_id == "p4" => Some((child, input, cache_read, cache_write, output, thought)),
            _ => None,
        })
        .collect()
}

fn unknown_kinds_give_nothing(machine: &mut AcpMachine) {
    let kinds = [
        json!({ "sessionUpdate": "plan", "entries": [] }),
        json!({ "sessionUpdate": "future_kind", "sessionId": FIRST }),
        json!({ "sessionUpdate": "usage_update", "size": 1, "used": 1 }),
    ];
    for kind in kinds {
        let actions = machine.step(update(kind.clone()));
        assert!(actions.is_empty(), "{kind}: {actions:?}");
    }
}

fn each_child_is_journaled_once(machine: &mut AcpMachine) {
    let cases = [
        (
            FIRST,
            Some(json!("Test investigator")),
            Some("Test investigator"),
        ),
        (SECOND, Some(Value::Null), None),
        (THIRD, None, None),
    ];
    for (id, title, expected) in cases {
        let actions = machine.step(subagent(SESSION, id, title));
        assert_eq!(persisted(&actions), vec![child_event(id, expected, None)]);
    }
}

fn nested_and_unknown_streams(machine: &mut AcpMachine) {
    let nested = machine.step(subagent(FIRST, "sess_grandchild", None));
    assert_eq!(
        persisted(&nested),
        vec![child_event("sess_grandchild", None, Some(FIRST))]
    );
    let stray = machine.step(subagent("sess_unknown", "sess_stray", None));
    assert!(stray.is_empty(), "{stray:?}");
}

fn report_holds_only_the_parent_text(machine: &mut AcpMachine) {
    let child_chunk = json!({
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": "child text" },
    });
    machine.step(on_session(FIRST, child_chunk));
    machine.step(chunk("parent text"));
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(report(&actions), Some(("parent text".to_string(), true)));
}

#[test]
fn agy_child_journaled_unknown_kinds_ignored() {
    let (mut machine, _) = running();
    unknown_kinds_give_nothing(&mut machine);
    each_child_is_journaled_once(&mut machine);
    nested_and_unknown_streams(&mut machine);
    report_holds_only_the_parent_text(&mut machine);
}

/// The per-call row and the answer state one call: one `Usage` in all.
fn own_row_then_answer_counts_once() {
    let (mut machine, _) = running();
    // The call `end_turn` states, in the per-call form: input includes the cache.
    let mut all = machine.step(token_usage(
        SESSION,
        json!({
            "totalTokens": 19, "inputTokens": 14, "outputTokens": 5,
            "cachedReadTokens": 3, "cachedWriteTokens": 1, "thoughtTokens": 2,
        }),
    ));
    all.extend(machine.step(ok(TASK_PROMPT, end_turn())));
    assert_eq!(rows(&all), vec![(None, 10, 3, 1, 5, 2)]);
}

fn child_row_is_the_childs_with_disjoint_counts() {
    let (mut machine, _) = running();
    let mut all = machine.step(subagent(SESSION, FIRST, None));
    all.extend(machine.step(token_usage(
        FIRST,
        json!({
            "totalTokens": 21000, "inputTokens": 18000, "cachedReadTokens": 12000,
            "outputTokens": 3000, "cachedWriteTokens": null,
        }),
    )));
    let child = Some(FIRST.to_string());
    assert_eq!(rows(&all), vec![(child, 6000, 12000, 0, 3000, 0)]);
}

fn answer_alone_still_counts() {
    let (mut machine, _) = running();
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(rows(&actions), vec![(None, 10, 3, 1, 5, 2)]);
}

/// Two calls of one turn, reported both ways; `calls_first` sets the order.
fn both_forms_sum_to_the_turn(calls_first: bool) {
    let (mut machine, _) = running();
    let mut frames = vec![plain_call(60, 6), plain_call(40, 4)];
    let snapshots = vec![snapshot(60, 6), snapshot(100, 10)];
    if calls_first {
        frames.extend(snapshots);
    } else {
        frames.splice(0..0, snapshots);
    }
    frames.push(ok(
        TASK_PROMPT,
        json!({ "stopReason": "end_turn", "usage": cumulative(100, 10) }),
    ));
    let mut all = Vec::new();
    for frame in frames {
        all.extend(machine.step(frame));
    }
    let sum = rows(&all).into_iter().fold((0, 0, 0, 0, 0), |sum, row| {
        assert_eq!(row.0, None, "calls_first {calls_first}");
        (
            sum.0 + row.1,
            sum.1 + row.2,
            sum.2 + row.3,
            sum.3 + row.4,
            sum.4 + row.5,
        )
    });
    assert_eq!(sum, (100, 0, 0, 10, 0), "calls_first {calls_first}");
}

#[test]
fn agy_own_per_call_usage_counted_once() {
    own_row_then_answer_counts_once();
    child_row_is_the_childs_with_disjoint_counts();
    answer_alone_still_counts();
    both_forms_sum_to_the_turn(true);
    both_forms_sum_to_the_turn(false);
}
