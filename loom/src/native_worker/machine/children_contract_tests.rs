//! Contracts of stage native-subagents; written by its contract writer.

use super::test_support::*;
use super::*;
use serde_json::json;

fn child_event(id: &str, live: bool) -> NativeEvent {
    NativeEvent::Child {
        id: id.into(),
        title: None,
        parent: None,
        live,
    }
}

/// The step gave one action, the journaled start or end of `id`.
fn assert_only_child(actions: &[Action], id: &str, live: bool) {
    assert_eq!(actions.len(), 1);
    assert_eq!(persisted(actions), vec![child_event(id, live)]);
}

fn assert_noise_is_ignored(machine: &mut Machine) {
    // A final answer under the parent's turn id would win the report if recorded.
    let message = agent_item("th-c", "t1", "c1", "child text", Some("final_answer"));
    let started = notify(
        "item/started",
        json!({"threadId": "th-c", "turnId": "t1",
        "item": {"type": "agentMessage", "id": "c2", "text": "child text"}}),
    );
    let unknown = notify("future/method", json!({"threadId": "th-c"}));
    for input in [message, started, unknown] {
        assert!(machine.step(input).is_empty());
    }
}

fn stored_reports(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::StoreReport { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn foreign_thread_noise_changes_nothing() {
    let mut machine = active();
    assert_noise_is_ignored(&mut machine);
    machine.step(agent_item("th-1", "t1", "m1", "parent report", None));
    assert_only_child(&machine.step(turn_started("th-c", "c1")), "th-c", true);
    assert_noise_is_ignored(&mut machine);
    let actions = machine.step(turn_completed("th-1", "t1", "completed"));
    assert_eq!(stored_reports(&actions), vec!["parent report".to_owned()]);
    let outcome = teardown(&actions).map(|(outcome, _)| outcome);
    assert_eq!(outcome, Some(Outcome::Succeeded));
}

#[test]
fn child_thread_start_end_journaled() {
    let mut machine = active();
    assert_only_child(&machine.step(turn_started("th-c", "c1")), "th-c", true);
    assert!(machine.step(turn_started("th-c", "c1")).is_empty());
    let ended = machine.step(turn_completed("th-c", "c1", "completed"));
    assert_only_child(&ended, "th-c", false);
    assert!(!machine.is_finished());
    let actions = machine.step(turn_completed("th-1", "t1", "completed"));
    let outcome = teardown(&actions).map(|(outcome, _)| outcome);
    assert_eq!(outcome, Some(Outcome::Succeeded));
}

fn matches_429(_code: Option<&str>, text: &str) -> bool {
    text.contains("429")
}

fn reduce(children: &mut children::Children, method: &str, params: Value) -> Vec<Action> {
    children
        .on_notification(Some("th-1"), method, &params, matches_429)
        .unwrap_or_default()
}

fn start_child(children: &mut children::Children) {
    let params = json!({"threadId": "th-c", "turn": {"id": "c1"}});
    let actions = reduce(children, "turn/started", params);
    assert_only_child(&actions, "th-c", true);
}

fn assert_failed_turn_marks_then_ends(children: &mut children::Children) {
    // constructed from the Codex 0.179.0 app-server schema, 2026-12-23; not observed
    let params = json!({"threadId": "th-c", "turn": {"id": "c1", "status": "failed",
        "error": {"message": "429 Too Many Requests"}}});
    let actions = reduce(children, "turn/completed", params);
    let expected = vec![
        NativeEvent::Throttled { will_retry: false },
        child_event("th-c", false),
    ];
    assert_eq!(actions.len(), 2);
    assert_eq!(persisted(&actions), expected);
}

fn error_params(thread: &str, will_retry: Option<Value>) -> Value {
    // constructed from the Codex 0.179.0 app-server schema, 2026-12-23; not observed
    let mut params = json!({"threadId": thread, "turnId": "c1",
        "error": {"message": "429 Too Many Requests"}});
    if let Some(value) = will_retry {
        params["willRetry"] = value;
    }
    params
}

fn assert_errors_keep_will_retry(children: &mut children::Children) {
    let forms = [
        (Some(json!(true)), true),
        (Some(Value::Null), false),
        (None, false),
    ];
    for (form, will_retry) in forms {
        let actions = reduce(children, "error", error_params("th-c", form));
        assert_eq!(actions.len(), 1);
        let expected = vec![NativeEvent::Throttled { will_retry }];
        assert_eq!(persisted(&actions), expected);
    }
}

#[test]
fn child_throttle_marks_without_ending() {
    let mut failed = children::Children::default();
    start_child(&mut failed);
    assert_failed_turn_marks_then_ends(&mut failed);

    let mut running = children::Children::default();
    start_child(&mut running);
    assert_errors_keep_will_retry(&mut running);
    let stranger = error_params("th-unknown", Some(json!(true)));
    assert!(reduce(&mut running, "error", stranger).is_empty());
}

/// The (thread id, turn id) of each `turn/interrupt` sent, with its position.
fn interrupts(actions: &[Action]) -> Vec<(usize, Value, Value)> {
    actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| match action {
            Action::Send(frame) if frame["method"] == "turn/interrupt" => {
                let params = &frame["params"];
                let thread = params["threadId"].clone();
                Some((index, thread, params["turnId"].clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn deadline_interrupts_live_children_first() {
    let mut machine = active();
    machine.step(turn_started("th-c", "c1"));
    let actions = machine.step(Input::Deadline);
    let sent = interrupts(&actions);
    let targets: Vec<(Value, Value)> = sent
        .iter()
        .map(|(_, thread, turn)| (thread.clone(), turn.clone()))
        .collect();
    let expected = vec![(json!("th-c"), json!("c1")), (json!("th-1"), json!("t1"))];
    assert_eq!(targets, expected);
    let grace = actions
        .iter()
        .position(|action| matches!(action, Action::ArmGrace));
    assert!(grace.is_some_and(|at| sent.iter().all(|(index, ..)| *index < at)));
}
