use super::test_support::*;
use super::*;
use serde_json::json;

const USAGE_LIMIT: &str = "You've hit your usage limit.";

fn error(thread: Option<&str>, message: &str, will_retry: bool) -> Input {
    let mut params = json!({
        "turnId": "t1",
        "error": {"message": message},
        "willRetry": will_retry,
    });
    if let Some(thread) = thread {
        params["threadId"] = json!(thread);
    }
    notify("error", params)
}

fn failed_turn(message: &str) -> Input {
    notify(
        "turn/completed",
        json!({"threadId": "th-1", "turn": {"id": "t1", "status": "failed",
            "error": {"message": message}}}),
    )
}

#[test]
fn a_retried_throttle_persists_a_mark_and_keeps_running() {
    let mut machine = active();
    let actions = machine.step(error(
        Some("th-1"),
        "Rate limit reached; retrying in 2s",
        true,
    ));
    assert_eq!(
        actions,
        [Action::Persist(NativeEvent::Throttled { will_retry: true })]
    );
    assert!(!machine.is_finished());

    let actions = machine.step(turn_completed("th-1", "t1", "completed"));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
}

#[test]
fn a_retried_network_error_marks_nothing() {
    let mut machine = active();
    let actions = machine.step(error(
        Some("th-1"),
        "stream disconnected; reconnecting 1/5",
        true,
    ));
    assert!(actions.is_empty());
    assert!(!machine.is_finished());
}

#[test]
fn an_error_without_a_thread_counts() {
    let actions = active().step(error(None, "429 Too Many Requests", true));
    assert_eq!(
        actions,
        [Action::Persist(NativeEvent::Throttled { will_retry: true })]
    );
}

#[test]
fn an_error_of_another_thread_is_ignored() {
    let actions = active().step(error(Some("th-other"), "rate limit", true));
    assert!(actions.is_empty());
}

#[test]
fn a_final_error_naming_a_marker_persists_a_final_throttle() {
    let mut machine = active();
    let actions = machine.step(error(Some("th-1"), "Rate limit reached", false));
    assert_eq!(
        actions,
        [Action::Persist(NativeEvent::Throttled {
            will_retry: false
        })]
    );
    assert!(!machine.is_finished());
}

#[test]
fn a_final_error_naming_no_marker_changes_nothing() {
    let mut machine = active();
    let actions = machine.step(error(Some("th-1"), "bad request", false));
    assert!(actions.is_empty());
    assert!(!machine.is_finished());
}

#[test]
fn an_error_before_the_turn_is_ignored() {
    let actions = started().step(error(None, "rate limit", true));
    assert!(actions.is_empty());
}

#[test]
fn a_throttled_failed_turn_persists_the_mark_before_teardown() {
    let actions = active().step(failed_turn(USAGE_LIMIT));
    assert_eq!(
        persisted(&actions),
        [
            NativeEvent::TurnCompleted {
                turn_id: "t1".into(),
                status: "failed".into(),
            },
            NativeEvent::Throttled { will_retry: false },
        ]
    );
    let mark_at = actions
        .iter()
        .position(|action| {
            matches!(
                action,
                Action::Persist(NativeEvent::Throttled { will_retry: false })
            )
        })
        .unwrap();
    let teardown_at = actions
        .iter()
        .position(|action| matches!(action, Action::Teardown { .. }))
        .unwrap();
    assert!(mark_at < teardown_at);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, USAGE_LIMIT.into()))
    );
}

#[test]
fn a_failed_turn_naming_no_marker_has_no_mark() {
    let actions = active().step(failed_turn("provider failed"));
    assert!(persisted(&actions)
        .iter()
        .all(|event| !matches!(event, NativeEvent::Throttled { .. })));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, "provider failed".into()))
    );
}

#[test]
fn a_cancelled_unit_still_marks_a_throttled_failure() {
    let mut machine = active();
    machine.step(Input::Cancel {
        reason: "stop".into(),
    });
    let actions = machine.step(failed_turn(USAGE_LIMIT));
    assert!(persisted(&actions).contains(&NativeEvent::Throttled { will_retry: false }));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Cancelled, "stop".into()))
    );
}
