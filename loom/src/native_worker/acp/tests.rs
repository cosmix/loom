use super::test_support::*;
use super::*;
use crate::native_worker::machine::{HANDOFF_PROMPT, HANDOFF_REPORT_HEADER};
use crate::native_worker::model::MessageState;
use serde_json::json;

#[test]
fn startup_sends_acp_frames_and_the_task_prompt_last() {
    let (_, actions) = running();
    assert_eq!(actions[0], Action::ArmStartupDeadline);
    assert_eq!(
        methods(&actions),
        vec![
            "initialize",
            "session/new",
            "session/set_model",
            "session/prompt"
        ]
    );
    for frame in sent_all(&actions, "initialize")
        .into_iter()
        .chain(sent_all(&actions, "session/prompt"))
    {
        assert_eq!(frame["jsonrpc"], "2.0");
    }
    let init = sent_all(&actions, "initialize")[0];
    assert_eq!(init["params"]["protocolVersion"], 1);
    assert_eq!(init["params"]["clientInfo"]["version"], "test-version");
    let new = sent_all(&actions, "session/new")[0];
    assert_eq!(new["params"]["cwd"], "/worktree");
    assert_eq!(new["params"]["mcpServers"], json!([]));
    let set = sent_all(&actions, "session/set_model")[0];
    assert_eq!(set["params"]["modelId"], "gemini-helium-high");
    assert_eq!(set["params"]["sessionId"], SESSION);
    let prompt = sent_all(&actions, "session/prompt")[0];
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": TASK}])
    );
    assert_eq!(actions.last(), Some(&Action::ArmDeadline));
    assert!(persisted(&actions).contains(&NativeEvent::TurnStarted {
        turn_id: "p4".into()
    }));
}

fn fails_at(step: u64, method: &str) {
    let mut machine = AcpMachine::new(config());
    machine.step(Input::Start);
    let answers = [
        ok(1, json!({})),
        ok(2, json!({ "sessionId": SESSION })),
        ok(3, json!({})),
    ];
    for answer in answers.into_iter().take(step as usize - 1) {
        machine.step(answer);
    }
    let actions = machine.step(err(step, "nope"));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, format!("{method} failed: nope")))
    );
    assert!(machine.is_finished());
}

#[test]
fn a_startup_error_at_each_step_fails_naming_the_method() {
    fails_at(1, "initialize");
    fails_at(2, "session/new");
    fails_at(3, "session/set_model");
}

#[test]
fn session_new_without_a_session_id_fails() {
    let mut machine = AcpMachine::new(config());
    machine.step(Input::Start);
    machine.step(ok(1, json!({})));
    let actions = machine.step(ok(2, json!({ "sessionId": 7 })));
    assert_eq!(
        teardown(&actions),
        Some((
            Outcome::Failed,
            "session/new response missing sessionId".into()
        ))
    );
}

#[test]
fn startup_deadline_before_the_prompt_times_out_and_after_is_ignored() {
    let mut machine = AcpMachine::new(config());
    machine.step(Input::Start);
    machine.step(ok(1, json!({})));
    let actions = machine.step(Input::StartupDeadline);
    assert_eq!(
        teardown(&actions),
        Some((
            Outcome::TimedOut,
            "startup deadline (120 s) passed before the agy session started".into()
        ))
    );
    let (mut machine, _) = running();
    assert!(machine.step(Input::StartupDeadline).is_empty());
    assert!(!machine.is_finished());
}

#[test]
fn cancel_before_start_finishes_at_once() {
    let mut machine = AcpMachine::new(config());
    let actions = machine.step(Input::Cancel {
        reason: "stop".into(),
    });
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Cancelled, "stop".into()))
    );
}

#[test]
fn cancel_during_startup_ends_on_the_next_answer_after_thread_started() {
    let mut machine = AcpMachine::new(config());
    machine.step(Input::Start);
    machine.step(ok(1, json!({})));
    let cancelled = machine.step(Input::Cancel {
        reason: "stop".into(),
    });
    assert_eq!(teardown(&cancelled), None);
    assert!(methods(&cancelled).is_empty());
    let actions = machine.step(ok(2, json!({ "sessionId": SESSION })));
    assert_eq!(
        persisted(&actions)[0],
        NativeEvent::ThreadStarted {
            thread_id: SESSION.into()
        }
    );
    assert!(methods(&actions).is_empty());
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Cancelled, "stop".into()))
    );
}

#[test]
fn max_tokens_fails_without_a_report() {
    let (mut machine, _) = running();
    machine.step(chunk("Half an answer"));
    let actions = machine.step(ok(TASK_PROMPT, stopped("max_tokens")));
    assert!(persisted(&actions).contains(&completed("p4", "max_tokens")));
    assert_eq!(report(&actions), None);
    let (outcome, reason) = teardown(&actions).unwrap();
    assert_eq!(outcome, Outcome::Failed);
    assert!(reason.contains("max_tokens"), "{reason}");
}

#[test]
fn an_unprompted_cancelled_answer_and_a_prompt_error_end_the_run() {
    let (mut machine, _) = running();
    let actions = machine.step(ok(TASK_PROMPT, stopped("cancelled")));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Cancelled, "prompt cancelled".into()))
    );
    let (mut machine, _) = running();
    let actions = machine.step(err(TASK_PROMPT, "boom"));
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Failed, "session/prompt failed: boom".into()))
    );
}

#[test]
fn next_turn_messages_go_out_after_end_turn_and_deliver_on_its_answer() {
    let (mut machine, _) = running();
    let queued = machine.step(next_turn("m1", "Also docs."));
    assert_eq!(message_states(&queued, "m1")[0].0, MessageState::Queued);
    let answered = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(teardown(&answered), None);
    let next = sent_all(&answered, "session/prompt");
    assert_eq!(next[0]["params"]["prompt"][0]["text"], "Also docs.");
    assert_eq!(
        message_states(&answered, "m1")[0].0,
        MessageState::Dispatching
    );
    machine.step(chunk("Docs added."));
    let finished = machine.step(ok(5, end_turn()));
    assert_eq!(
        message_states(&finished, "m1"),
        vec![(MessageState::Delivered, Some("p5".into()), None)]
    );
    assert_eq!(report(&finished), Some(("Docs added.".into(), true)));
    assert_eq!(teardown(&finished).unwrap().0, Outcome::Succeeded);
}

#[test]
fn duplicate_messages_are_ignored_and_closing_rejects_next_turn() {
    let (mut machine, _) = running();
    assert!(!machine.step(next_turn("m1", "a")).is_empty());
    assert!(machine.step(next_turn("m1", "a")).is_empty());
    assert!(machine.step(steer("m1", "a")).is_empty());
    machine.step(Input::Cancel {
        reason: "stop".into(),
    });
    let actions = machine.step(next_turn("m2", "b"));
    assert_eq!(
        message_states(&actions, "m2"),
        vec![(
            MessageState::Rejected,
            None,
            Some("worker is closing".into())
        )]
    );
}

#[test]
fn steer_before_the_prompt_runs_is_rejected() {
    let mut machine = AcpMachine::new(config());
    machine.step(Input::Start);
    let actions = machine.step(steer("m1", "early"));
    assert_eq!(
        message_states(&actions, "m1"),
        vec![(MessageState::Rejected, None, Some("no active turn".into()))]
    );
}

#[test]
fn grace_after_cancel_and_after_deadline_keeps_the_closing_outcome() {
    let (mut machine, _) = running();
    machine.step(Input::Cancel {
        reason: "stop".into(),
    });
    let actions = machine.step(Input::GraceElapsed);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Cancelled, "stop".into()))
    );
    let (mut machine, _) = running();
    machine.step(Input::Deadline);
    let actions = machine.step(Input::GraceElapsed);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::TimedOut, "deadline expired".into()))
    );
}

/// A machine whose deadline passed and whose hand-off prompt (request 5) runs.
fn in_handoff() -> AcpMachine {
    let (mut machine, _) = running();
    machine.step(Input::Deadline);
    let actions = machine.step(ok(TASK_PROMPT, stopped("cancelled")));
    assert_eq!(prompt_ids(&actions), vec![5]);
    assert_eq!(
        sent_all(&actions, "session/prompt")[0]["params"]["prompt"][0]["text"],
        HANDOFF_PROMPT
    );
    machine
}

#[test]
fn hand_off_endings_use_the_codex_texts() {
    let mut machine = in_handoff();
    assert!(machine.step(Input::GraceElapsed).is_empty());
    let actions = machine.step(Input::HandoffElapsed);
    let reason = "deadline expired; hand-off turn did not finish within 90 s";
    assert_eq!(teardown(&actions), Some((Outcome::TimedOut, reason.into())));
    let cases = [
        (
            err(5, "busy"),
            "deadline expired; hand-off turn refused: busy",
        ),
        (
            ok(5, stopped("refusal")),
            "deadline expired; hand-off turn ended refusal",
        ),
        (
            ok(5, end_turn()),
            "deadline expired; hand-off turn returned no text",
        ),
    ];
    for (answer, reason) in cases {
        let mut machine = in_handoff();
        let actions = machine.step(answer);
        assert_eq!(report(&actions), None);
        assert_eq!(teardown(&actions), Some((Outcome::TimedOut, reason.into())));
    }
}

#[test]
fn hand_off_report_is_stored_incomplete() {
    let mut machine = in_handoff();
    machine.step(chunk("Finished: a."));
    let actions = machine.step(ok(5, end_turn()));
    assert_eq!(
        report(&actions),
        Some((format!("{HANDOFF_REPORT_HEADER}\n\nFinished: a."), false))
    );
    assert_eq!(
        teardown(&actions),
        Some((
            Outcome::TimedOut,
            "deadline expired; hand-off report stored".into()
        ))
    );
}

#[test]
fn permission_without_a_reject_option_is_cancelled_and_others_are_refused() {
    let (mut machine, _) = running();
    let actions = machine.step(Input::Frame(Incoming::ServerRequest {
        id: json!(9),
        method: "session/request_permission".into(),
        params: json!({ "options": [{ "optionId": "allow", "kind": "allow_once" }] }),
    }));
    let Action::Send(reply) = &actions[0] else {
        panic!("{actions:?}")
    };
    assert_eq!(
        reply["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
    let actions = machine.step(Input::Frame(Incoming::ServerRequest {
        id: json!("x"),
        method: "fs/read_text_file".into(),
        params: json!({}),
    }));
    let Action::Send(reply) = &actions[0] else {
        panic!("{actions:?}")
    };
    assert_eq!(reply["error"]["code"], -32601);
    assert_eq!(reply["jsonrpc"], "2.0");
    assert_eq!(
        actions[1],
        Action::Persist(NativeEvent::ServerRequestRefused {
            method: "fs/read_text_file".into()
        })
    );
}

#[test]
fn report_falls_back_to_all_text_when_nothing_follows_the_last_tool() {
    let (mut machine, _) = running();
    machine.step(chunk("Wrote it."));
    machine.step(tool_call("call_1"));
    machine.step(update(
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "call_1" }),
    ));
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(report(&actions), Some(("Wrote it.".into(), true)));
}

#[test]
fn updates_for_another_session_are_dropped() {
    let (mut machine, _) = running();
    machine.step(Input::Frame(Incoming::Notification {
        method: "session/update".into(),
        params: json!({ "sessionId": "other", "update": {
            "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "x" }
        }}),
    }));
    let actions = machine.step(ok(TASK_PROMPT, end_turn()));
    assert_eq!(report(&actions), None);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Succeeded, "turn completed".into()))
    );
}

#[test]
fn every_input_after_finish_yields_nothing() {
    let (mut machine, _) = running();
    machine.step(ok(TASK_PROMPT, end_turn()));
    assert!(machine.is_finished());
    for input in [
        chunk("late"),
        ok(TASK_PROMPT, end_turn()),
        Input::TransportClosed,
        Input::GraceElapsed,
        Input::Cancel { reason: "x".into() },
    ] {
        assert!(machine.step(input).is_empty());
    }
}

#[test]
fn transport_closed_while_closing_keeps_the_closing_outcome() {
    let (mut machine, _) = running();
    machine.step(Input::Cancel {
        reason: "stop".into(),
    });
    let actions = machine.step(Input::TransportClosed);
    assert_eq!(
        teardown(&actions),
        Some((Outcome::Cancelled, "stop".into()))
    );
}
