use serde_json::{json, Value};

use super::super::super::machine::Input;
use super::super::super::model::NativeEvent;
use super::super::super::protocol::frame::Incoming;
use super::super::test_support::*;
use super::super::wire::PromptUsage;
use super::super::Action;
use super::{disjoint, Children};

const LANE: (&str, &str) = ("gemini-helium", "high");

fn fake_classify(code: Option<&str>, text: &str) -> bool {
    code == Some("429") || text.to_ascii_lowercase().contains("exhausted")
}

fn notify(
    children: &mut Children,
    turn: Option<(&str, bool)>,
    session: &str,
    update: Value,
) -> Vec<Action> {
    let params = json!({ "sessionId": session, "update": update });
    children.on_notification(
        SESSION,
        turn,
        LANE,
        "session/update",
        &params,
        fake_classify,
    )
}

fn frame(session: &str, update: Value) -> Input {
    Input::Frame(Incoming::Notification {
        method: "session/update".into(),
        params: json!({ "sessionId": session, "update": update }),
    })
}

// constructed from ACP RFD "subagents", 2026-12-20; not observed
fn subagent_running(id: &str, title: Option<&str>, cancel: bool) -> Value {
    let mut update = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": id,
        "state": { "state": "running" },
    });
    if let Some(title) = title {
        update["title"] = json!(title);
    }
    if cancel {
        update["capabilities"] = json!({ "cancel": {} });
    }
    update
}

// constructed from ACP RFD "token-usage", 2026-12-20; not observed
fn token_usage_frame(usage: Value, model: Option<Value>) -> Value {
    let mut update = json!({ "sessionUpdate": "token_usage", "usage": usage });
    if let Some(model) = model {
        update["model"] = model;
    }
    update
}

fn own_input_sum(actions: &[Action], turn: &str) -> (usize, u64) {
    let rows: Vec<u64> = persisted(actions)
        .into_iter()
        .filter_map(|event| match event {
            NativeEvent::Usage {
                turn_id,
                input,
                child: None,
                ..
            } if turn_id == turn => Some(input),
            _ => None,
        })
        .collect();
    (rows.len(), rows.iter().sum())
}

#[test]
fn a_subagent_update_journals_the_child() {
    let mut children = Children::default();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    let start = subagent_running("sess_child_1", Some("Test investigator"), true);
    let first = notify(&mut children, Some(("p4", false)), SESSION, start.clone());
    assert_eq!(
        persisted(&first),
        vec![NativeEvent::Child {
            id: "sess_child_1".into(),
            title: Some("Test investigator".into()),
            parent: None,
            live: true,
        }]
    );
    assert!(notify(&mut children, Some(("p4", false)), SESSION, start).is_empty());
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    let idle = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": "sess_child_1",
        "state": { "state": "idle", "stopReason": "end_turn" },
    });
    let ended = notify(&mut children, Some(("p4", false)), SESSION, idle);
    assert_eq!(
        persisted(&ended),
        vec![NativeEvent::Child {
            id: "sess_child_1".into(),
            title: Some("Test investigator".into()),
            parent: None,
            live: false,
        }]
    );
}

#[test]
fn title_forms() {
    let mut children = Children::default();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    let null_title = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": "c1",
        "title": null,
        "description": "Investigates",
        "state": { "state": "running" },
    });
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, null_title)),
        vec![child_event("c1", Some("Investigates"), None, true)]
    );
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    let neither = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": "c2",
        "state": { "state": "running" },
    });
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, neither)),
        vec![child_event("c2", None, None, true)]
    );
    let long = format!("head\n{}", "a".repeat(300));
    let events = persisted(&notify(
        &mut children,
        None,
        SESSION,
        subagent_running("c3", Some(&long), false),
    ));
    let [NativeEvent::Child { title, .. }] = events.as_slice() else {
        panic!("expected one Child event");
    };
    let title = title.as_deref().unwrap();
    assert!(!title.contains('\n'));
    assert_eq!(title.len(), 120);
}

#[test]
fn state_forms() {
    let mut children = Children::default();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    let absent = json!({ "sessionUpdate": "subagent_update", "sessionId": "c1" });
    let explicit_null =
        json!({ "sessionUpdate": "subagent_update", "sessionId": "c2", "state": null });
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, absent.clone())),
        vec![child_event("c1", None, None, false)]
    );
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, explicit_null)),
        vec![child_event("c2", None, None, false)]
    );
    let idle = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": "c1",
        "state": { "state": "idle", "stopReason": "end_turn" },
    });
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, idle)).len(),
        1
    );
    assert!(notify(&mut children, None, SESSION, absent).is_empty());
    let null_on_c1 =
        json!({ "sessionUpdate": "subagent_update", "sessionId": "c1", "state": null });
    assert!(notify(&mut children, None, SESSION, null_on_c1).is_empty());
}

fn child_event(id: &str, title: Option<&str>, parent: Option<&str>, live: bool) -> NativeEvent {
    NativeEvent::Child {
        id: id.into(),
        title: title.map(str::to_owned),
        parent: parent.map(str::to_owned),
        live,
    }
}

// constructed from ACP RFD "subagents", 2026-12-20; not observed
fn subagent_idle(id: &str) -> Value {
    json!({
        "sessionUpdate": "subagent_update",
        "sessionId": id,
        "state": { "state": "idle", "stopReason": "end_turn" },
    })
}

// constructed from ACP RFD "subagents", 2026-12-20; not observed
fn subagent_error(id: &str, error: Value) -> Value {
    json!({
        "sessionUpdate": "subagent_update",
        "sessionId": id,
        "state": { "state": "idle", "stopReason": "error", "error": error },
    })
}

#[test]
fn a_throttled_child_failure_marks_first() {
    let mut children = Children::default();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    // A child first seen ended is reported twice: announced, then ended.
    let code_429 = subagent_error("c1", json!({ "code": 429, "message": "x" }));
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, code_429)),
        vec![
            NativeEvent::Throttled { will_retry: false },
            child_event("c1", None, None, false),
            child_event("c1", None, None, false),
        ]
    );
    let null_err = subagent_error("c2", Value::Null);
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, null_err)),
        vec![child_event("c2", None, None, false); 2]
    );
    let text_only = subagent_error("c3", json!({ "message": "Resource has been exhausted" }));
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, text_only)),
        vec![
            NativeEvent::Throttled { will_retry: false },
            child_event("c3", None, None, false),
            child_event("c3", None, None, false),
        ]
    );
}

#[test]
fn child_usage_is_the_childs() {
    let mut children = Children::default();
    // constructed from ACP RFDs "subagents" and "token-usage", 2026-12-20; not observed
    notify(
        &mut children,
        Some(("p4", false)),
        SESSION,
        subagent_running("c1", None, false),
    );
    let call = token_usage_frame(
        json!({ "totalTokens": 50, "inputTokens": 40, "outputTokens": 10 }),
        Some(json!("gemini-4-neon")),
    );
    let actions = notify(&mut children, Some(("p4", false)), "c1", call);
    assert_eq!(
        persisted(&actions),
        vec![NativeEvent::Usage {
            turn_id: "p4".into(),
            model: "gemini-4-neon".into(),
            effort: "high".into(),
            input: 40,
            cache_read: 0,
            cache_write: 0,
            output: 10,
            thought: 0,
            child: Some("c1".into()),
        }]
    );
    let absent_total = token_usage_frame(json!({ "inputTokens": 10 }), None);
    let null_total = token_usage_frame(json!({ "totalTokens": null }), Some(Value::Null));
    assert!(notify(&mut children, Some(("p4", false)), "c1", absent_total).is_empty());
    assert!(notify(&mut children, Some(("p4", false)), "c1", null_total).is_empty());
}

#[test]
fn inclusive_counts_are_taken_apart() {
    // constructed from ACP RFD "token-usage", 2026-12-20; not observed
    let full = json!({
        "totalTokens": 21000, "inputTokens": 18000, "cachedReadTokens": 12000,
        "outputTokens": 3000, "thoughtTokens": 500,
    });
    assert_eq!(
        disjoint(&full),
        Some(PromptUsage {
            input: 6000,
            cache_read: 12000,
            cache_write: 0,
            output: 3000,
            thought: 500
        })
    );
    let null_cache = json!({
        "totalTokens": 21000, "inputTokens": 18000, "cachedReadTokens": null, "outputTokens": 3000,
    });
    let absent_cache = json!({ "totalTokens": 21000, "inputTokens": 18000, "outputTokens": 3000 });
    assert_eq!(disjoint(&null_cache).unwrap().input, 18000);
    assert_eq!(disjoint(&absent_cache).unwrap().input, 18000);
    assert_eq!(disjoint(&json!({ "totalTokens": 100 })).unwrap().input, 100);
    let inferred = disjoint(&json!({ "totalTokens": 100, "inputTokens": 60 })).unwrap();
    let null_out =
        disjoint(&json!({ "totalTokens": 100, "inputTokens": 60, "outputTokens": null })).unwrap();
    assert_eq!((inferred.input, inferred.output), (60, 40));
    assert_eq!(inferred, null_out);
    let big = disjoint(&json!({
        "totalTokens": 100, "outputTokens": 20, "cachedReadTokens": 90,
        "cachedWriteTokens": 50, "thoughtTokens": 30,
    }))
    .unwrap();
    assert_eq!(
        big.input + big.cache_read + big.cache_write + big.output,
        100
    );
    assert_eq!(big.thought, 20);
}

#[test]
fn a_nested_child_is_journaled_and_counted() {
    let mut children = Children::default();
    // constructed from ACP RFDs "subagents" and "token-usage", 2026-12-20; not observed
    notify(
        &mut children,
        Some(("p4", false)),
        SESSION,
        subagent_running("c1", None, false),
    );
    let nested = notify(
        &mut children,
        Some(("p4", false)),
        "c1",
        subagent_running("c2", None, false),
    );
    assert_eq!(
        persisted(&nested),
        vec![NativeEvent::Child {
            id: "c2".into(),
            title: None,
            parent: Some("c1".into()),
            live: true,
        }]
    );
    let call = token_usage_frame(json!({ "totalTokens": 30 }), None);
    let usage = persisted(&notify(&mut children, Some(("p4", false)), "c2", call));
    assert_eq!(usage.len(), 1);
    assert!(matches!(
        &usage[0],
        NativeEvent::Usage { child: Some(c), input: 30, .. } if c == "c2"
    ));
    let unknown = notify(
        &mut children,
        Some(("p4", false)),
        "unknown-session",
        subagent_running("c3", None, false),
    );
    assert!(unknown.is_empty());
}

#[test]
fn own_usage_replaces_the_answer() {
    let mut children = Children::default();
    // constructed from ACP RFD "token-usage", 2026-12-20; not observed
    let call = token_usage_frame(
        json!({ "totalTokens": 75, "outputTokens": 25 }),
        Some(Value::Null),
    );
    let actions = notify(&mut children, Some(("p4", false)), SESSION, call);
    assert_eq!(
        persisted(&actions),
        vec![NativeEvent::Usage {
            turn_id: "p4".into(),
            model: "gemini-helium".into(),
            effort: "high".into(),
            input: 50,
            cache_read: 0,
            cache_write: 0,
            output: 25,
            thought: 0,
            child: None,
        }]
    );
    assert!(children.own_calls_counted("p4"));
    assert!(!children.own_calls_counted("p5"));
}

#[test]
fn own_usage_after_a_snapshot_counts_nothing() {
    let mut children = Children::default();
    // constructed from ACP RFDs "subagents" and "token-usage", 2026-12-20; not observed
    notify(
        &mut children,
        Some(("p4", true)),
        SESSION,
        subagent_running("c1", None, false),
    );
    let call = token_usage_frame(json!({ "totalTokens": 50 }), None);
    assert!(notify(&mut children, Some(("p4", true)), SESSION, call.clone()).is_empty());
    assert!(!children.own_calls_counted("p4"));
    let child_actions = notify(&mut children, Some(("p4", true)), "c1", call);
    assert_eq!(persisted(&child_actions).len(), 1);
    assert!(matches!(
        &persisted(&child_actions)[0],
        NativeEvent::Usage { turn_id, child: Some(c), input: 50, .. }
            if turn_id == "p4" && c == "c1"
    ));
}

#[test]
fn unknown_kinds_and_sessions_are_ignored() {
    let mut children = Children::default();
    // constructed from ACP RFDs "subagents" and "token-usage", 2026-12-20; not observed
    notify(
        &mut children,
        Some(("p4", false)),
        SESSION,
        subagent_running("c1", None, false),
    );
    for kind in ["plan", "usage_update", "future_kind"] {
        assert!(notify(
            &mut children,
            Some(("p4", false)),
            SESSION,
            json!({ "sessionUpdate": kind })
        )
        .is_empty());
    }
    let child_chunk = json!({
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": "hello" },
    });
    assert!(notify(&mut children, Some(("p4", false)), "c1", child_chunk).is_empty());
    let unknown_usage = token_usage_frame(json!({ "totalTokens": 10 }), None);
    assert!(notify(&mut children, Some(("p4", false)), "other", unknown_usage).is_empty());
}

#[test]
fn cancellable_live_lists_only_cancellable_live_children() {
    let mut children = Children::default();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    let updates = [
        (SESSION, subagent_running("c1", None, true)),
        ("c1", subagent_running("c2", None, true)),
        (SESSION, subagent_running("c_nocancel", None, false)),
        (
            SESSION,
            json!({
                "sessionUpdate": "subagent_update",
                "sessionId": "c_nullcancel",
                "capabilities": { "cancel": null },
                "state": { "state": "running" },
            }),
        ),
        (SESSION, subagent_running("c_idle", None, true)),
        (SESSION, subagent_idle("c_idle")),
        // Later update without `capabilities` keeps `cancel: true` on c1.
        (
            SESSION,
            json!({ "sessionUpdate": "subagent_update", "sessionId": "c1", "title": "Root" }),
        ),
    ];
    for (session, update) in updates {
        notify(&mut children, None, session, update);
    }
    assert_eq!(children.cancellable_live(), vec!["c2", "c1"]);
}

#[test]
fn a_childs_text_never_reaches_the_report() {
    let (mut machine, _) = running();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    machine.step(frame(SESSION, subagent_running("c1", None, false)));
    machine.step(frame(
        "c1",
        json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "child secret" },
        }),
    ));
    machine.step(chunk("parent report"));
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(report(&actions), Some(("parent report".into(), true)));
}

#[test]
fn one_usage_per_prompt_when_own_calls_reported() {
    let (mut machine, _) = running();
    // constructed from ACP RFD "token-usage", 2026-12-20; not observed
    let call = token_usage_frame(json!({ "totalTokens": 80, "outputTokens": 20 }), None);
    let mut actions = machine.step(frame(SESSION, call));
    actions.extend(machine.step(ok(TASK_PROMPT, end_turn())));
    assert_eq!(usage_count(&actions, "p4"), 1);
    assert_eq!(own_input_sum(&actions, "p4"), (1, 60));
}

#[test]
fn each_turn_is_counted_from_one_source() {
    let snap = update(json!({
        "sessionUpdate": "usage_update",
        "size": 1048576,
        "used": 100,
        "_meta": { "antigravity": { "turnUsage": {
            "cachedReadTokens": 0, "cachedWriteTokens": 0,
            "inputTokens": 100, "outputTokens": 0,
            "thoughtTokens": 0, "totalTokens": 100,
        }}},
    }));
    // constructed from ACP RFD "token-usage", 2026-12-20; not observed
    let per_call = frame(
        SESSION,
        token_usage_frame(json!({ "totalTokens": 100, "inputTokens": 100 }), None),
    );
    let answer = json!({
        "stopReason": "end_turn",
        "usage": {
            "cachedReadTokens": 0, "cachedWriteTokens": 0,
            "inputTokens": 100, "outputTokens": 0,
            "thoughtTokens": 0, "totalTokens": 100,
        },
    });
    for (first, second) in [(snap.clone(), per_call.clone()), (per_call, snap)] {
        let (mut machine, _) = running();
        let mut all = machine.step(first);
        all.extend(machine.step(second));
        all.extend(machine.step(ok(TASK_PROMPT, answer.clone())));
        assert_eq!(own_input_sum(&all, "p4"), (1, 100));
    }
}

#[test]
fn the_deadline_cancels_children_first() {
    let (mut machine, _) = running();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    machine.step(frame(SESSION, subagent_running("c1", None, true)));
    machine.step(frame("c1", subagent_running("c2", None, true)));
    let actions = machine.step(Input::Deadline);
    let cancelled: Vec<&str> = sent_all(&actions, "session/cancel")
        .into_iter()
        .filter_map(|frame| frame["params"]["sessionId"].as_str())
        .collect();
    assert_eq!(cancelled, vec!["c2", "c1", SESSION]);
}

#[test]
fn an_all_zero_own_row_leaves_the_answer_to_count() {
    let mut children = Children::default();
    // constructed from ACP RFD "token-usage", 2026-12-20; not observed
    let zero = token_usage_frame(json!({ "totalTokens": 0 }), None);
    let actions = notify(&mut children, Some(("p4", false)), SESSION, zero);
    assert!(actions.is_empty(), "{actions:?}");
    assert!(!children.own_calls_counted("p4"));
}

#[test]
fn a_child_not_seen_running_is_not_journaled_live() {
    let mut children = Children::default();
    // constructed from ACP RFD "subagents", 2026-12-20; not observed
    for (id, state) in [("c1", Value::Null), ("c2", json!({ "state": "unknown" }))] {
        let update = json!({ "sessionUpdate": "subagent_update", "sessionId": id,
            "capabilities": { "cancel": {} }, "state": state });
        assert_eq!(
            persisted(&notify(&mut children, None, SESSION, update)),
            vec![child_event(id, None, None, false)]
        );
    }
    // The deadline still cancels them: they may be running.
    assert_eq!(children.cancellable_live(), vec!["c1", "c2"]);
    assert_eq!(
        persisted(&notify(
            &mut children,
            None,
            SESSION,
            subagent_running("c1", None, true)
        )),
        vec![child_event("c1", None, None, true)]
    );
    let idle = json!({ "sessionUpdate": "subagent_update", "sessionId": "c2",
        "state": { "state": "idle" } });
    assert_eq!(
        persisted(&notify(&mut children, None, SESSION, idle.clone())),
        vec![child_event("c2", None, None, false)]
    );
    assert!(notify(&mut children, None, SESSION, idle).is_empty());
    assert_eq!(children.cancellable_live(), vec!["c1"]);
}
