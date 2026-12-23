//! Contracts of stage throttle-signals; written by its contract writer.
//! A retried throttle keeps the unit running and marks nothing but the throttle;
//! a retried non-throttle error marks nothing; a throttled failed turn marks the
//! throttle before its teardown and keeps the teardown reason unchanged.

use super::test_support::*;
use super::*;
use serde_json::json;

fn error_notice(will_retry: bool, message: &str) -> Input {
    notify(
        "error",
        json!({"threadId": "th-1", "willRetry": will_retry, "error": {"message": message}}),
    )
}

fn failed_turn(message: &str) -> Input {
    notify(
        "turn/completed",
        json!({"threadId": "th-1", "turn": {"id": "t1", "status": "failed",
        "error": {"message": message}}}),
    )
}

fn throttled(will_retry: bool) -> Action {
    Action::Persist(NativeEvent::Throttled { will_retry })
}

#[test]
fn codex_retried_throttle_keeps_the_unit_running() {
    let mut machine = active();
    let actions = machine.step(error_notice(true, "Rate limit reached; retrying in 2s"));
    assert_eq!(actions, vec![throttled(true)], "actions: {actions:?}");
    assert!(!machine.is_finished(), "actions: {actions:?}");
    let actions = machine.step(turn_completed("th-1", "t1", "completed"));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Succeeded, "turn completed".into())),
        "actions: {actions:?}"
    );
}

#[test]
fn codex_retried_network_error_marks_nothing() {
    let mut machine = active();
    let actions = machine.step(error_notice(true, "stream disconnected; reconnecting 1/5"));
    assert!(actions.is_empty(), "actions: {actions:?}");
    assert!(!machine.is_finished(), "actions: {actions:?}");
    let actions = machine.step(error_notice(false, "bad request"));
    assert!(actions.is_empty(), "actions: {actions:?}");
    assert!(!machine.is_finished(), "actions: {actions:?}");
    let actions = machine.step(error_notice(true, "Rate limit reached; retrying in 2s"));
    assert_eq!(
        persisted(&actions),
        vec![NativeEvent::Throttled { will_retry: true }],
        "actions: {actions:?}"
    );
}

#[test]
fn codex_throttled_failed_turn_marks_before_teardown() {
    let message = "You've hit your usage limit.";
    let mut machine = active();
    let actions = machine.step(failed_turn(message));
    let throttles: Vec<NativeEvent> = persisted(&actions)
        .into_iter()
        .filter(|event| matches!(event, NativeEvent::Throttled { .. }))
        .collect();
    assert_eq!(
        throttles,
        vec![NativeEvent::Throttled { will_retry: false }],
        "actions: {actions:?}"
    );
    let mark = actions
        .iter()
        .position(|action| *action == throttled(false));
    let teardown_at = actions
        .iter()
        .position(|action| matches!(action, Action::Teardown { .. }));
    assert!(
        matches!((mark, teardown_at), (Some(m), Some(t)) if m < t),
        "mark {mark:?} must precede teardown {teardown_at:?}; actions: {actions:?}"
    );
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, message.into())),
        "actions: {actions:?}"
    );

    let mut machine = active();
    let actions = machine.step(failed_turn("provider failed"));
    assert!(
        persisted(&actions)
            .iter()
            .all(|event| !matches!(event, NativeEvent::Throttled { .. })),
        "actions: {actions:?}"
    );
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, "provider failed".into())),
        "actions: {actions:?}"
    );
}
