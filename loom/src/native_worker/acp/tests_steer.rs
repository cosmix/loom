//! Steer and answer-order traces. Each asserts the persisted events, the
//! stored report, the teardown and the terminal states per message id.

use super::test_support::*;
use super::*;
use crate::native_worker::model::MessageState;

/// Steps every input in order and returns all actions.
fn feed(machine: &mut AcpMachine, inputs: Vec<Input>) -> Vec<Action> {
    inputs
        .into_iter()
        .flat_map(|input| machine.step(input))
        .collect()
}

#[test]
fn refused_steer_keeps_the_older_prompts_partial_text() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![
            chunk("Part one."),
            steer("m1", "Also tests."),
            chunk("Part two."),
            err(5, "busy"),
            ok(TASK_PROMPT, end_turn()),
        ],
    ));
    assert_eq!(report(&all), Some(("Part one.Part two.".into(), true)));
    assert_eq!(terminal_states(&all, "m1"), vec![MessageState::Rejected]);
    assert_eq!(
        message_states(&all, "m1").last().unwrap().2.as_deref(),
        Some("busy")
    );
    assert!(persisted(&all).contains(&completed("p4", "end_turn")));
    assert_eq!(
        teardown(&all),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
}

#[test]
fn queued_old_answer_delivers_the_steer_and_the_new_prompt_reports() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![
            chunk("done."),
            steer("m1", "Also tests."),
            chunk("tail."),
            ok(TASK_PROMPT, end_turn()),
            chunk("B text"),
            ok(5, end_turn()),
        ],
    ));
    let events = persisted(&all);
    assert!(events.contains(&completed("p4", "superseded")));
    assert!(events.contains(&completed("p5", "end_turn")));
    let delivered: Vec<_> = message_states(&all, "m1")
        .into_iter()
        .filter(|state| state.0 == MessageState::Delivered)
        .collect();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].1.as_deref(), Some("p5"));
    assert_eq!(terminal_states(&all, "m1").len(), 1);
    assert_eq!(report(&all), Some(("B text".into(), true)));
    assert_eq!(usage_count(&all, "p4") + usage_count(&all, "p5"), 2);
    assert_eq!(teardown(&all).unwrap().0, Outcome::Succeeded);
}

#[test]
fn late_refusal_reapplies_the_held_answer() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![
            chunk("Plan done."),
            steer("m1", "Also tests."),
            ok(TASK_PROMPT, end_turn()),
            err(5, "busy"),
        ],
    ));
    assert_eq!(terminal_states(&all, "m1"), vec![MessageState::Delivered]);
    assert_eq!(usage_count(&all, "p4"), 1);
    assert_eq!(usage_count(&all, "p5"), 0);
    assert!(!persisted(&all)
        .iter()
        .any(|e| *e == completed("p4", "end_turn")));
    assert_eq!(report(&all), Some(("Plan done.".into(), true)));
    assert_eq!(
        teardown(&all),
        Some((
            Outcome::Succeeded,
            "turn completed (a steer prompt was refused: busy)".into()
        ))
    );
}

#[test]
fn two_rapid_steers_deliver_in_order() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![
            steer("m1", "one"),
            steer("m2", "two"),
            ok(TASK_PROMPT, end_turn()),
            ok(5, end_turn()),
            chunk("Third."),
            ok(6, end_turn()),
        ],
    ));
    let delivered = |id: &str| {
        message_states(&all, id)
            .into_iter()
            .filter(|state| state.0 == MessageState::Delivered)
            .map(|state| state.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(delivered("m1"), vec![Some("p5".to_string())]);
    assert_eq!(delivered("m2"), vec![Some("p6".to_string())]);
    assert_eq!(terminal_states(&all, "m1").len(), 1);
    assert_eq!(terminal_states(&all, "m2").len(), 1);
    let completions = persisted(&all)
        .iter()
        .filter(|e| matches!(e, NativeEvent::TurnCompleted { .. }))
        .count();
    assert_eq!(completions, 3);
    let usages: usize = ["p4", "p5", "p6"]
        .iter()
        .map(|turn| usage_count(&all, turn))
        .sum();
    assert_eq!(usages, 3);
    assert_eq!(report(&all), Some(("Third.".into(), true)));
    assert_eq!(teardown(&all).unwrap().0, Outcome::Succeeded);
}

#[test]
fn refused_middle_steer_hands_the_older_answer_to_the_next() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![steer("m1", "one"), steer("m2", "two"), err(5, "busy")],
    ));
    assert_eq!(terminal_states(&all, "m1"), vec![MessageState::Rejected]);
    all.extend(machine.step(ok(TASK_PROMPT, end_turn())));
    assert!(persisted(&all).contains(&completed("p4", "superseded")));
    assert_eq!(
        message_states(&all, "m2").last().unwrap(),
        &(MessageState::Delivered, Some("p6".into()), None)
    );
    assert_eq!(teardown(&all), None);
    all.extend(feed(&mut machine, vec![chunk("Last."), ok(6, end_turn())]));
    assert_eq!(terminal_states(&all, "m2").len(), 1);
    assert_eq!(report(&all), Some(("Last.".into(), true)));
    assert_eq!(teardown(&all).unwrap().0, Outcome::Succeeded);
}

/// A steer prompt (5) answers end_turn before the task prompt (4).
fn newest_first() -> (AcpMachine, Vec<Action>) {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![chunk("Older."), steer("m1", "one")],
    ));
    let answered = machine.step(ok(5, end_turn()));
    assert_eq!(teardown(&answered), None, "{answered:?}");
    assert!(answered.contains(&Action::ArmGrace));
    assert!(methods(&answered).is_empty());
    all.extend(answered);
    assert_eq!(terminal_states(&all, "m1"), vec![MessageState::Delivered]);
    (machine, all)
}

#[test]
fn newest_answer_before_an_older_one_waits_for_it() {
    let (mut machine, mut all) = newest_first();
    let finished = machine.step(ok(TASK_PROMPT, end_turn()));
    let events = persisted(&finished);
    assert!(events.contains(&completed("p4", "superseded")));
    assert_eq!(usage_count(&finished, "p4"), 1);
    // Every update arrived while the task prompt was the oldest, so the steer
    // prompt wrote no text of its own and nothing of "Older." is reported.
    assert_eq!(report(&finished), None);
    assert_eq!(
        teardown(&finished),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
    all.extend(finished);
    assert_eq!(terminal_states(&all, "m1").len(), 1);
}

#[test]
fn newest_answer_before_an_older_one_finishes_on_grace() {
    let (mut machine, _) = newest_first();
    assert!(machine
        .step(Input::Cancel {
            reason: "stop".into()
        })
        .is_empty());
    assert!(machine.step(Input::Deadline).is_empty());
    let finished = machine.step(Input::GraceElapsed);
    assert_eq!(
        teardown(&finished),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
}

#[test]
fn steer_beyond_four_prompts_in_flight_is_rejected() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![steer("m1", "1"), steer("m2", "2"), steer("m3", "3")],
    ));
    let refused = machine.step(steer("m4", "4"));
    assert!(methods(&refused).is_empty());
    assert_eq!(
        message_states(&refused, "m4"),
        vec![(
            MessageState::Rejected,
            None,
            Some("too many prompts in flight".into())
        )]
    );
    assert_eq!(prompt_ids(&all), vec![TASK_PROMPT, 5, 6, 7]);
}

#[test]
fn finish_with_an_unresolved_steer_marks_delivery_unknown() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![
            steer("m1", "one"),
            Input::Cancel {
                reason: "stop".into(),
            },
            Input::GraceElapsed,
        ],
    ));
    assert_eq!(
        terminal_states(&all, "m1"),
        vec![MessageState::DeliveryUnknown]
    );
    assert_eq!(teardown(&all), Some((Outcome::Cancelled, "stop".into())));
}

#[test]
fn hand_off_waits_for_the_older_prompt_to_answer() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![steer("m1", "one"), Input::Deadline],
    ));
    let cancelled = machine.step(ok(5, stopped("cancelled")));
    assert!(prompt_ids(&cancelled).is_empty(), "{cancelled:?}");
    assert_eq!(teardown(&cancelled), None);
    let handoff = machine.step(ok(TASK_PROMPT, stopped("cancelled")));
    assert_eq!(prompt_ids(&handoff), vec![6]);
    assert_eq!(
        sent_all(&handoff, "session/prompt")[0]["params"]["prompt"][0]["text"],
        crate::native_worker::machine::HANDOFF_PROMPT
    );
}

#[test]
fn hand_off_follows_a_cancelled_prompt_that_answers_with_an_error() {
    let (mut machine, _) = running();
    machine.step(Input::Deadline);
    let actions = machine.step(err(TASK_PROMPT, "cancelled by agy"));
    assert_eq!(teardown(&actions), None, "{actions:?}");
    assert_eq!(prompt_ids(&actions).len(), 1, "{actions:?}");
    assert_eq!(
        sent_all(&actions, "session/prompt")[0]["params"]["prompt"][0]["text"],
        crate::native_worker::machine::HANDOFF_PROMPT
    );
}

#[test]
fn hand_off_follows_a_cancelled_steer_prompt_that_answers_with_an_error() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![steer("m1", "one"), Input::Deadline],
    ));
    let task = machine.step(err(TASK_PROMPT, "request cancelled"));
    assert!(task.is_empty(), "{task:?}");
    let actions = machine.step(err(5, "request cancelled"));
    assert_eq!(teardown(&actions), None, "{actions:?}");
    assert_eq!(prompt_ids(&actions).len(), 1, "{actions:?}");
    assert_eq!(
        sent_all(&actions, "session/prompt")[0]["params"]["prompt"][0]["text"],
        crate::native_worker::machine::HANDOFF_PROMPT
    );
    assert!(actions.contains(&Action::ArmHandoff), "{actions:?}");
    all.extend(actions);
    assert_eq!(terminal_states(&all, "m1"), vec![MessageState::Rejected]);
}

#[test]
fn stored_hand_off_decision_wins_over_the_hand_off_timer() {
    let (mut machine, _) = running();
    machine.step(Input::Deadline);
    machine.step(ok(TASK_PROMPT, stopped("cancelled")));
    machine.decision = Some(Decision::plain(Outcome::TimedOut, "stored"));
    let actions = machine.step(Input::HandoffElapsed);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::TimedOut, "stored".into()))
    );
}

#[test]
fn a_steer_whose_own_prompt_answered_ok_is_delivered() {
    let (mut machine, mut all) = running();
    all.extend(feed(
        &mut machine,
        vec![
            steer("m1", "one"),
            steer("m2", "two"),
            ok(5, end_turn()),
            ok(TASK_PROMPT, end_turn()),
            ok(6, end_turn()),
        ],
    ));
    for id in ["m1", "m2"] {
        assert_eq!(
            terminal_states(&all, id),
            vec![MessageState::Delivered],
            "{id}"
        );
    }
    let m1 = message_states(&all, "m1");
    let delivered = m1.iter().find(|s| s.0 == MessageState::Delivered).unwrap();
    assert_eq!(delivered.1.as_deref(), Some("p5"));
}
