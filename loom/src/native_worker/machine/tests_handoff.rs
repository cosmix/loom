use super::handoff::{HANDOFF_PROMPT, HANDOFF_REPORT_HEADER};
use super::test_support::*;
use super::*;
use crate::native_worker::model::MessageState;
use serde_json::json;

/// Request id of the hand-off `turn/start` in `actions`.
fn hand_off_id(actions: &[Action]) -> u64 {
    sent(actions, "turn/start")["id"].as_u64().unwrap()
}

/// A machine whose interrupted turn `t1` ended, with the hand-off's request id.
fn handing_off() -> (Machine, u64) {
    let mut machine = active();
    machine.step(Input::Deadline);
    let actions = machine.step(turn_completed("th-1", "t1", "interrupted"));
    let id = hand_off_id(&actions);
    (machine, id)
}

/// A machine whose hand-off turn `t2` is running.
fn hand_off_running() -> Machine {
    let (mut machine, id) = handing_off();
    machine.step(ok(id, json!({"turn": {"id": "t2"}})));
    machine
}

fn answer(machine: &mut Machine, text: &str) {
    machine.step(agent_item("th-1", "t2", "a", text, Some("final_answer")));
}

fn stored(actions: &[Action]) -> Option<(String, bool)> {
    actions.iter().find_map(|action| match action {
        Action::StoreReport { text, complete } => Some((text.clone(), *complete)),
        _ => None,
    })
}

fn timed_out(detail: &str) -> Option<(Outcome, String)> {
    Some((Outcome::TimedOut, format!("deadline expired; {detail}")))
}

#[test]
fn interrupted_turn_completion_starts_one_hand_off_turn() {
    let mut machine = active();
    let at_deadline = machine.step(Input::Deadline);
    assert_eq!(methods(&at_deadline), ["turn/interrupt"]);
    assert!(!at_deadline.contains(&Action::ArmHandoff));

    let actions = machine.step(turn_completed("th-1", "t1", "interrupted"));
    assert_eq!(methods(&actions), ["turn/start"]);
    let params = &sent(&actions, "turn/start")["params"];
    assert_eq!(params["threadId"], "th-1");
    assert_eq!(
        params["input"],
        json!([{"type": "text", "text": HANDOFF_PROMPT}])
    );
    assert!(actions.contains(&Action::ArmHandoff));
    assert_eq!(teardown(&actions), None);
    assert!(machine
        .step(turn_completed("th-1", "t1", "interrupted"))
        .is_empty());
}

#[test]
fn hand_off_completion_stores_the_report_and_times_out() {
    let mut machine = hand_off_running();
    answer(&mut machine, "Finished: a.rs.");
    let actions = machine.step(turn_completed("th-1", "t2", "completed"));
    let (text, complete) = stored(&actions).expect("a report");
    assert_eq!(HANDOFF_REPORT_HEADER, "TIMED OUT: partial work");
    assert_eq!(text, "TIMED OUT: partial work\n\nFinished: a.rs.");
    assert!(!complete);
    assert_eq!(teardown(&actions), timed_out("hand-off report stored"));
    assert!(machine.is_finished());
}

#[test]
fn refused_hand_off_ends_timed_out_without_a_report() {
    let (mut machine, id) = handing_off();
    let actions = machine.step(err(id, -32600, "no"));
    assert_eq!(stored(&actions), None);
    assert_eq!(teardown(&actions), timed_out("hand-off turn refused: no"));
}

#[test]
fn hand_off_timer_ends_the_worker() {
    for mut machine in [handing_off().0, hand_off_running()] {
        let actions = machine.step(Input::HandoffElapsed);
        assert_eq!(stored(&actions), None);
        assert_eq!(
            teardown(&actions),
            timed_out("hand-off turn did not finish within 90 s")
        );
    }
}

#[test]
fn hand_off_timer_before_the_hand_off_is_ignored() {
    let mut awaiting_interrupt = active();
    awaiting_interrupt.step(Input::Deadline);
    for mut machine in [active(), awaiting_interrupt] {
        assert!(machine.step(Input::HandoffElapsed).is_empty());
        assert!(!machine.is_finished());
    }
}

#[test]
fn grace_does_not_end_a_running_hand_off() {
    for mut machine in [handing_off().0, hand_off_running()] {
        assert!(machine.step(Input::GraceElapsed).is_empty());
        assert!(!machine.is_finished());
    }
}

#[test]
fn hand_off_ending_failed_or_interrupted_has_no_report() {
    for status in ["failed", "interrupted"] {
        let mut machine = hand_off_running();
        answer(&mut machine, "half an answer");
        let actions = machine.step(turn_completed("th-1", "t2", status));
        assert_eq!(stored(&actions), None);
        assert_eq!(
            teardown(&actions),
            timed_out(&format!("hand-off turn ended {status}"))
        );
    }
}

#[test]
fn hand_off_without_text_has_no_report() {
    for text in [None, Some(" \n")] {
        let mut machine = hand_off_running();
        if let Some(text) = text {
            answer(&mut machine, text);
        }
        let actions = machine.step(turn_completed("th-1", "t2", "completed"));
        assert_eq!(stored(&actions), None);
        assert_eq!(
            teardown(&actions),
            timed_out("hand-off turn returned no text")
        );
    }
}

#[test]
fn cancel_during_hand_off_is_ignored() {
    let mut machine = hand_off_running();
    assert!(machine
        .step(Input::Cancel {
            reason: "stop".into()
        })
        .is_empty());
    answer(&mut machine, "done so far");
    let actions = machine.step(turn_completed("th-1", "t2", "completed"));
    assert!(stored(&actions).is_some());
    assert_eq!(teardown(&actions), timed_out("hand-off report stored"));
}

#[test]
fn completed_interrupted_turn_still_asks_for_a_hand_off() {
    for status in ["completed", "failed"] {
        let mut machine = active();
        machine.step(Input::Deadline);
        let actions = machine.step(turn_completed("th-1", "t1", status));
        assert_eq!(methods(&actions), ["turn/start"], "{status}");
        assert_eq!(teardown(&actions), None);
    }
}

#[test]
fn hand_off_turn_is_not_interrupted_when_learned() {
    let (mut machine, id) = handing_off();
    let actions = machine.step(turn_started("th-1", "t2"));
    assert!(methods(&actions).is_empty());
    assert_eq!(
        persisted(&actions),
        [NativeEvent::TurnStarted {
            turn_id: "t2".into()
        }]
    );
    assert!(machine
        .step(ok(id, json!({"turn": {"id": "t2"}})))
        .is_empty());
}

#[test]
fn deadline_before_the_turn_is_learned_still_hands_off() {
    let mut machine = thread_ready();
    machine.step(Input::Deadline);
    machine.step(turn_started("th-1", "t1"));
    let actions = machine.step(turn_completed("th-1", "t1", "interrupted"));
    assert_eq!(methods(&actions), ["turn/start"]);
    assert!(machine
        .step(ok(3, json!({"turn": {"id": "t1"}})))
        .is_empty());
    assert!(!machine.is_finished());
}

#[test]
fn queued_and_late_messages_never_enter_the_hand_off_turn() {
    let mut machine = active();
    machine.step(next_turn("queued", "queued text"));
    machine.step(Input::Deadline);
    let actions = machine.step(turn_completed("th-1", "t1", "interrupted"));
    assert_eq!(
        sent(&actions, "turn/start")["params"]["input"],
        json!([{"type": "text", "text": HANDOFF_PROMPT}])
    );
    assert!(methods(&machine.step(steer("late", "adjust"))).is_empty());
    let actions = machine.step(Input::HandoffElapsed);
    assert_eq!(
        persisted(&actions),
        [message_event(
            "queued",
            MessageState::CancelledBeforeDelivery,
            None,
            None
        )]
    );
}
