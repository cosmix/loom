//! Throttle classification on agy `session/prompt` error answers.

use super::test_support::*;
use super::*;

fn throttled_events(actions: &[Action]) -> Vec<NativeEvent> {
    persisted(actions)
        .into_iter()
        .filter(|event| matches!(event, NativeEvent::Throttled { .. }))
        .collect()
}

fn assert_throttled_before_teardown(actions: &[Action]) {
    let expected = NativeEvent::Throttled { will_retry: false };
    assert_eq!(
        throttled_events(actions),
        vec![expected.clone()],
        "{actions:?}"
    );
    let persist_idx = actions
        .iter()
        .position(|action| *action == Action::Persist(expected.clone()))
        .expect("Throttled persist action missing");
    let teardown_idx = actions
        .iter()
        .position(|action| matches!(action, Action::Teardown { .. }))
        .expect("Teardown action missing");
    assert!(
        persist_idx < teardown_idx,
        "Throttled must precede Teardown: {actions:?}"
    );
}

#[test]
fn a_throttled_task_prompt_error_marks_before_the_end() {
    let (mut machine, _) = running();
    let msg = "Resource has been exhausted: RESOURCE_EXHAUSTED";
    let actions = machine.step(err(TASK_PROMPT, msg));
    assert_throttled_before_teardown(&actions);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, format!("session/prompt failed: {msg}")))
    );
}

#[test]
fn a_throttle_code_alone_marks_the_error() {
    let (mut machine, _) = running();
    let actions = machine.step(err_code(TASK_PROMPT, 429, "boom"));
    assert_throttled_before_teardown(&actions);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, "session/prompt failed: boom".into()))
    );
}

#[test]
fn a_plain_prompt_error_has_no_mark() {
    let (mut machine, _) = running();
    let actions = machine.step(err(TASK_PROMPT, "boom"));
    assert!(throttled_events(&actions).is_empty(), "{actions:?}");
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, "session/prompt failed: boom".into()))
    );
}

#[test]
fn a_refused_steer_that_ends_the_run_marks_a_throttle() {
    let (mut machine, _) = running();
    let sent = machine.step(steer("m1", "Also tests."));
    assert_eq!(prompt_ids(&sent), vec![5]);
    assert!(machine.step(err(TASK_PROMPT, "boom")).is_empty());
    let actions = machine.step(err(5, "usage limit reached"));
    assert_throttled_before_teardown(&actions);
    assert_eq!(
        teardown(&actions),
        Some((
            Outcome::Failed,
            "session/prompt failed: usage limit reached".into()
        ))
    );
}

#[test]
fn a_refused_steer_with_a_held_answer_has_no_mark() {
    let (mut machine, _) = running();
    let mut all = machine.step(steer("m1", "Also tests."));
    all.extend(machine.step(ok(TASK_PROMPT, end_turn())));
    all.extend(machine.step(err(5, "rate limit")));
    assert!(throttled_events(&all).is_empty(), "{all:?}");
    assert_eq!(teardown(&all).map(|(o, _)| o), Some(Outcome::Succeeded));
}

#[test]
fn a_cancelled_prompt_error_begins_the_hand_off_without_a_mark() {
    let (mut machine, _) = running();
    machine.step(Input::Deadline);
    let actions = machine.step(err(TASK_PROMPT, "rate limit"));
    assert_eq!(teardown(&actions), None, "{actions:?}");
    assert!(throttled_events(&actions).is_empty(), "{actions:?}");
    assert_eq!(prompt_ids(&actions).len(), 1, "{actions:?}");
    assert_eq!(
        sent_all(&actions, "session/prompt")[0]["params"]["prompt"][0]["text"],
        crate::native_worker::machine::HANDOFF_PROMPT
    );
}

#[test]
fn a_cancelled_steer_prompt_error_begins_the_hand_off_without_a_mark() {
    let (mut machine, _) = running();
    machine.step(steer("m1", "one"));
    machine.step(Input::Deadline);
    assert!(machine
        .step(err(TASK_PROMPT, "request cancelled"))
        .is_empty());
    let actions = machine.step(err(5, "rate limit"));
    assert_eq!(teardown(&actions), None, "{actions:?}");
    assert!(throttled_events(&actions).is_empty(), "{actions:?}");
    assert_eq!(prompt_ids(&actions).len(), 1, "{actions:?}");
    assert_eq!(
        sent_all(&actions, "session/prompt")[0]["params"]["prompt"][0]["text"],
        crate::native_worker::machine::HANDOFF_PROMPT
    );
}
