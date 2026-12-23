use super::super::test_support::*;
use super::super::{Input, Outcome};
use super::*;
use serde_json::json;

fn fake(_: Option<&str>, text: &str) -> bool {
    text.contains("429")
}

fn foreign(children: &mut Children, method: &str, params: Value) -> Vec<Action> {
    children
        .on_notification(Some("th-1"), method, &params, fake)
        .expect("foreign notification")
}

fn child(id: &str, title: Option<&str>, parent: Option<&str>, live: bool) -> Action {
    Action::Persist(NativeEvent::Child {
        id: id.into(),
        title: title.map(str::to_owned),
        parent: parent.map(str::to_owned),
        live,
    })
}

fn start(children: &mut Children, thread_id: &str, turn_id: &str) -> Vec<Action> {
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    foreign(
        children,
        "turn/started",
        json!({"threadId": thread_id, "turn": {"id": turn_id, "status": "inProgress"}}),
    )
}

fn complete(children: &mut Children, thread_id: &str, turn_id: &str, status: &str) -> Vec<Action> {
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    foreign(
        children,
        "turn/completed",
        json!({"threadId": thread_id, "turn": {"id": turn_id, "status": status}}),
    )
}

#[test]
fn a_parent_or_threadless_notification_is_not_a_child() {
    let mut children = Children::default();
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    for (parent, method, params) in [
        (
            Some("th-1"),
            "turn/started",
            json!({"threadId": "th-1", "turn": {"id": "t1"}}),
        ),
        (
            Some("th-1"),
            "thread/started",
            json!({"thread": {"id": "th-1"}}),
        ),
        (Some("th-1"), "error", json!({"error": {"message": "429"}})),
        (
            Some("th-1"),
            "error",
            json!({"threadId": null, "error": {"message": "429"}}),
        ),
        (
            None,
            "turn/started",
            json!({"threadId": "th-c", "turn": {"id": "c1"}}),
        ),
    ] {
        assert_eq!(
            children.on_notification(parent, method, &params, fake),
            None
        );
    }
}

#[test]
fn a_child_turn_journals_start_then_end() {
    let mut children = Children::default();
    assert_eq!(
        start(&mut children, "th-c", "c1"),
        [child("th-c", None, None, true)]
    );
    assert!(start(&mut children, "th-c", "c1").is_empty());
    assert_eq!(
        complete(&mut children, "th-c", "c1", "completed"),
        [child("th-c", None, None, false)]
    );
    assert!(children.live_turns().is_empty());
    assert!(complete(&mut children, "th-c", "c1", "completed").is_empty());
    assert_eq!(
        start(&mut children, "th-c", "c2"),
        [child("th-c", None, None, true)]
    );
    assert_eq!(
        children.live_turns(),
        [("th-c".to_owned(), "c2".to_owned())]
    );
    assert_eq!(
        complete(&mut children, "th-c", "c2", "interrupted"),
        [child("th-c", None, None, false)]
    );
}

#[test]
fn thread_started_names_a_child_once() {
    let mut children = Children::default();
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    let params = json!({"thread": {"id": "th-c"}});
    assert_eq!(
        foreign(&mut children, "thread/started", params.clone()),
        [child("th-c", None, None, false)]
    );
    assert!(foreign(&mut children, "thread/started", params).is_empty());
    assert!(children.live_turns().is_empty());
    assert_eq!(
        start(&mut children, "th-c", "c1"),
        [child("th-c", None, None, true)]
    );
    assert_eq!(
        children.live_turns(),
        [("th-c".to_owned(), "c1".to_owned())]
    );
}

#[test]
fn thread_started_names_the_child_that_started_it() {
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    for (thread, parent) in [
        (
            json!({"id": "th-d", "parentThreadId": "th-c"}),
            Some("th-c"),
        ),
        (json!({"id": "th-d", "parentThreadId": "th-1"}), None),
        (json!({"id": "th-d", "parentThreadId": "th-d"}), None),
        (json!({"id": "th-d", "parentThreadId": "invalid id"}), None),
        (json!({"id": "th-d", "parentThreadId": null}), None),
        (json!({"id": "th-d"}), None),
    ] {
        assert_eq!(
            foreign(
                &mut Children::default(),
                "thread/started",
                json!({"thread": thread})
            ),
            [child("th-d", None, parent, false)]
        );
    }
    let mut children = Children::default();
    start(&mut children, "th-d", "d1");
    let params = json!({"thread": {"id": "th-d", "parentThreadId": "th-c"}});
    assert_eq!(
        foreign(&mut children, "thread/started", params.clone()),
        [child("th-d", None, Some("th-c"), true)]
    );
    assert!(foreign(&mut children, "thread/started", params).is_empty());
    assert_eq!(
        children.live_turns(),
        [("th-d".to_owned(), "d1".to_owned())]
    );
}

#[test]
fn title_comes_from_the_first_named_field() {
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    for (thread, title) in [
        (
            json!({"id": "th-c", "name": "Inspect", "preview": "List"}),
            Some("Inspect"),
        ),
        (
            json!({"id": "th-c", "name": null, "preview": "List the files"}),
            Some("List the files"),
        ),
        (
            json!({"id": "th-c", "name": "", "preview": null, "agentRole": "Reader", "agentNickname": null}),
            Some("Reader"),
        ),
        (
            json!({"id": "th-c", "preview": "", "agentRole": null, "agentNickname": "Ada"}),
            Some("Ada"),
        ),
        (json!({"id": "th-c"}), None),
    ] {
        assert_eq!(
            foreign(
                &mut Children::default(),
                "thread/started",
                json!({"thread": thread})
            ),
            [child("th-c", title, None, false)]
        );
    }
    let mut children = Children::default();
    start(&mut children, "th-c", "c1");
    let params = json!({"thread": {"id": "th-c", "name": "Inspect"}});
    assert_eq!(
        foreign(&mut children, "thread/started", params.clone()),
        [child("th-c", Some("Inspect"), None, true)]
    );
    assert!(foreign(&mut children, "thread/started", params).is_empty());
}

#[test]
fn a_completion_without_a_start_records_an_ended_child() {
    let mut children = Children::default();
    assert!(complete(&mut children, "th-c", "c1", "inProgress").is_empty());
    assert_eq!(
        complete(&mut children, "th-c", "c1", "completed"),
        [
            child("th-c", None, None, false),
            child("th-c", None, None, false)
        ]
    );
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    assert_eq!(
        foreign(
            &mut children,
            "thread/started",
            json!({"thread": {"id": "th-c", "name": "Inspect", "parentThreadId": "th-d"}}),
        ),
        [child("th-c", Some("Inspect"), Some("th-d"), false)]
    );
    assert!(children.live_turns().is_empty());
}

#[test]
fn a_throttled_child_failure_marks_before_the_end() {
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    for (turn, throttled) in [
        (
            json!({"id": "c1", "status": "failed", "error": {"message": "429 Too Many Requests"}}),
            true,
        ),
        (
            json!({"id": "c1", "status": "failed", "error": {"message": "child failed"}}),
            false,
        ),
        (
            json!({"id": "c1", "status": "failed", "error": null}),
            false,
        ),
        (json!({"id": "c1", "status": "failed"}), false),
    ] {
        let mut children = Children::default();
        start(&mut children, "th-c", "c1");
        let mut expected = Vec::new();
        if throttled {
            expected.push(Action::Persist(NativeEvent::Throttled {
                will_retry: false,
            }));
        }
        expected.push(child("th-c", None, None, false));
        assert_eq!(
            foreign(
                &mut children,
                "turn/completed",
                json!({"threadId": "th-c", "turn": turn})
            ),
            expected
        );
    }
}

#[test]
fn a_known_childs_error_keeps_will_retry() {
    let mut children = Children::default();
    start(&mut children, "th-c", "c1");
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    for (retry, will_retry) in [
        (Some(json!(true)), true),
        (Some(json!(false)), false),
        (Some(Value::Null), false),
        (None, false),
    ] {
        let mut params = json!({
            "threadId": "th-c", "turnId": "c1", "error": {"message": "429"}
        });
        if let Some(retry) = retry {
            params["willRetry"] = retry;
        }
        assert_eq!(
            foreign(&mut children, "error", params),
            [Action::Persist(NativeEvent::Throttled { will_retry })]
        );
    }
    assert!(foreign(
        &mut children,
        "error",
        json!({"threadId": "th-c", "turnId": "c1", "error": {"message": "unrelated"}}),
    )
    .is_empty());
    assert_eq!(
        children.live_turns(),
        [("th-c".to_owned(), "c1".to_owned())]
    );
}

#[test]
fn an_unknown_threads_error_changes_nothing() {
    let mut children = Children::default();
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    assert!(foreign(
        &mut children,
        "error",
        json!({"threadId": "unknown", "turnId": "c1", "error": {"message": "429"}, "willRetry": true}),
    )
    .is_empty());
    assert_eq!(
        start(&mut children, "unknown", "c1"),
        [child("unknown", None, None, true)]
    );
}

#[test]
fn an_invalid_child_id_is_dropped() {
    let mut children = Children::default();
    for id in ["a".repeat(129), "th c".into()] {
        assert!(start(&mut children, &id, "c1").is_empty());
    }
    assert!(children.live_turns().is_empty());
}

#[test]
fn noise_of_a_child_changes_nothing() {
    let mut children = Children::default();
    start(&mut children, "th-c", "c1");
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    for method in ["item/completed", "item/started", "future/method"] {
        assert!(foreign(
            &mut children,
            method,
            json!({"threadId": "th-c", "turnId": "c1", "item": {"id": "item-1", "type": "agentMessage", "text": "child text"}}),
        )
        .is_empty());
    }
    assert_eq!(
        children.live_turns(),
        [("th-c".to_owned(), "c1".to_owned())]
    );
}

#[test]
fn live_turns_lists_running_children() {
    let mut children = Children::default();
    start(&mut children, "th-d", "d1");
    start(&mut children, "th-c", "c1");
    assert_eq!(
        children.live_turns(),
        [
            ("th-c".to_owned(), "c1".to_owned()),
            ("th-d".to_owned(), "d1".to_owned())
        ]
    );
    complete(&mut children, "th-c", "c1", "completed");
    assert_eq!(
        children.live_turns(),
        [("th-d".to_owned(), "d1".to_owned())]
    );
}

#[test]
fn a_childs_turn_does_not_touch_the_parents() {
    let mut machine = active();
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    assert_eq!(
        machine.step(turn_started("th-c", "c1")),
        [child("th-c", None, None, true)]
    );
    assert!(machine
        .step(agent_item("th-c", "c1", "item-1", "child text", None))
        .is_empty());
    assert_eq!(
        machine.step(turn_completed("th-c", "c1", "completed")),
        [child("th-c", None, None, false)]
    );
    let actions = machine.step(turn_completed("th-1", "t1", "completed"));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
    assert!(!actions
        .iter()
        .any(|action| matches!(action, Action::StoreReport { .. })));
}

#[test]
fn the_deadline_interrupts_children_first() {
    let mut machine = active();
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    machine.step(turn_started("th-c", "c1"));
    let actions = machine.step(Input::Deadline);
    let [Action::Persist(NativeEvent::DeadlineExpired), Action::Send(child_interrupt), Action::Send(parent_interrupt), Action::ArmGrace] =
        actions.as_slice()
    else {
        panic!("unexpected deadline actions: {actions:?}");
    };
    for (frame, thread, turn) in [
        (child_interrupt, "th-c", "c1"),
        (parent_interrupt, "th-1", "t1"),
    ] {
        assert_eq!(frame["method"], "turn/interrupt");
        assert_eq!(frame["params"], json!({"threadId": thread, "turnId": turn}));
    }
    assert_eq!(
        machine.step(turn_completed("th-c", "c1", "interrupted")),
        [child("th-c", None, None, false)]
    );
    let handoff = machine.step(turn_completed("th-1", "t1", "interrupted"));
    assert_eq!(methods(&handoff), ["turn/start"]);
    assert_eq!(sent(&handoff, "turn/start")["params"]["threadId"], "th-1");
    assert!(handoff.contains(&Action::ArmHandoff));
}

#[test]
fn an_announced_child_is_live_only_once_its_turn_starts() {
    let mut children = Children::default();
    // constructed from Codex 0.179.0 app-server schema, 2026-12-23; not observed
    let announced = json!({"thread": {"id": "th-c"}});
    assert_eq!(
        foreign(&mut children, "thread/started", announced),
        [child("th-c", None, None, false)]
    );
    // A later name is held: a second not-live report would read as an end.
    let named = json!({"thread": {"id": "th-c", "name": "Inspect"}});
    assert!(foreign(&mut children, "thread/started", named).is_empty());
    assert_eq!(
        start(&mut children, "th-c", "c1"),
        [child("th-c", Some("Inspect"), None, true)]
    );
}

#[test]
fn a_title_loses_control_characters() {
    let title = child_title("\tRead\u{1b}[2J the\r\nfiles\u{0} ");
    assert_eq!(title.as_deref(), Some("Read[2J thefiles"));
}

#[test]
fn a_title_is_not_cut_inside_a_character() {
    let fits = "a".repeat(MAX_CHILD_TITLE_BYTES - 1);
    // Two bytes: the second would be byte 121.
    let title = child_title(&format!("{fits}\u{e9}tail"));
    assert_eq!(title, Some(fits));
}

#[test]
fn an_all_blank_title_is_none() {
    for raw in ["", "   ", " \t\r\n ", "\u{0}\u{1b}", "\u{3000}\u{a0}"] {
        assert_eq!(child_title(raw), None, "{raw:?}");
    }
}
