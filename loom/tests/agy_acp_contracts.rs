//! Contracts of the ACP reducer that drives an agy worker: the start sequence,
//! the report and usage of an answered prompt, steering by pre-emption, cancel,
//! the deadline hand-off, permission refusal and the bounded report text.
//!
//! Every test drives `AcpMachine` with inputs only; request ids are read from
//! the frames the machine sent, never assumed.

use chrono::Utc;
use serde_json::{json, Value};

use loom::native_worker::acp::{AcpConfig, AcpMachine};
use loom::native_worker::machine::{Action, Input, HANDOFF_PROMPT};
use loom::native_worker::model::{ControlMessage, Delivery, MessageState, NativeEvent, Outcome};
use loom::native_worker::protocol::frame::{Incoming, RpcError};

const SESSION: &str = "s-1";
const TASK: &str = "Write the file.";
const CLOSED: &str = "agy acp closed its output";
const MAX_TEXT: usize = 1_048_576;

fn config() -> AcpConfig {
    AcpConfig {
        cwd: "/worktree".into(),
        model: "gemini-helium".into(),
        effort: "low".into(),
        task_text: TASK.into(),
        client_version: "test-version".into(),
        subagents: false,
    }
}

fn ok(id: u64, value: Value) -> Input {
    Input::Frame(Incoming::Response {
        id,
        result: Ok(value),
    })
}

fn err(id: u64, message: &str) -> Input {
    Input::Frame(Incoming::Response {
        id,
        result: Err(RpcError {
            code: -32000,
            message: message.into(),
        }),
    })
}

fn update(update: Value) -> Input {
    Input::Frame(Incoming::Notification {
        method: "session/update".into(),
        params: json!({ "sessionId": SESSION, "update": update }),
    })
}

fn chunk(text: &str) -> Input {
    update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
    }))
}

fn tool_call(id: &str) -> Input {
    update(json!({ "sessionUpdate": "tool_call", "toolCallId": id, "status": "pending" }))
}

fn steer(id: &str, text: &str) -> Input {
    Input::Control(ControlMessage {
        message_id: id.into(),
        delivery: Delivery::Steer,
        text: text.into(),
        sha256: loom::utils::sha256_hex(text.as_bytes()),
        accepted_at: Utc::now(),
    })
}

fn end_turn() -> Value {
    json!({
        "stopReason": "end_turn",
        "usage": {
            "inputTokens": 15122,
            "outputTokens": 188,
            "cachedReadTokens": 17133,
            "cachedWriteTokens": 0,
            "thoughtTokens": 81,
            "totalTokens": 32443,
        },
    })
}

fn cancelled() -> Value {
    json!({ "stopReason": "cancelled" })
}

/// The request frames the actions send with `method`.
fn requests<'a>(actions: &'a [Action], method: &str) -> Vec<&'a Value> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send(frame) if frame["method"] == method => Some(frame),
            _ => None,
        })
        .collect()
}

/// The id of the one `method` request among `actions`.
#[track_caller]
fn request_id(actions: &[Action], method: &str) -> u64 {
    let sent = requests(actions, method);
    assert_eq!(
        sent.len(),
        1,
        "expected one {method} request in {actions:?}"
    );
    sent[0]["id"]
        .as_u64()
        .unwrap_or_else(|| panic!("{method} has no numeric id: {}", sent[0]))
}

fn position(actions: &[Action], wanted: impl Fn(&Action) -> bool) -> Option<usize> {
    actions.iter().position(wanted)
}

fn persisted(actions: &[Action]) -> Vec<NativeEvent> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Persist(event) => Some(event.clone()),
            _ => None,
        })
        .collect()
}

fn teardown(actions: &[Action]) -> Option<(Outcome, String)> {
    actions.iter().find_map(|action| match action {
        Action::Teardown { outcome, reason } => Some((*outcome, reason.clone())),
        _ => None,
    })
}

fn report(actions: &[Action]) -> Option<(String, bool)> {
    actions.iter().find_map(|action| match action {
        Action::StoreReport { text, complete } => Some((text.clone(), *complete)),
        _ => None,
    })
}

/// The turn id loom gives the prompt request `id`.
fn turn(id: u64) -> String {
    format!("p{id}")
}

/// A machine past startup, the id of its running prompt and every action so far.
struct Started {
    machine: AcpMachine,
    prompt: u64,
    actions: Vec<Action>,
}

impl Started {
    fn new() -> Self {
        let mut machine = AcpMachine::new(config());
        let mut actions = machine.step(Input::Start);
        let init = request_id(&actions, "initialize");
        let answered = machine.step(ok(init, json!({ "protocolVersion": 1 })));
        let new = request_id(&answered, "session/new");
        actions.extend(answered);
        let answered = machine.step(ok(new, json!({ "sessionId": SESSION })));
        let set = request_id(&answered, "session/set_model");
        actions.extend(answered);
        let answered = machine.step(ok(set, json!({})));
        let prompt = request_id(&answered, "session/prompt");
        actions.extend(answered);
        Self {
            machine,
            prompt,
            actions,
        }
    }

    fn step(&mut self, input: Input) -> Vec<Action> {
        let actions = self.machine.step(input);
        self.actions.extend(actions.clone());
        actions
    }

    /// Every `Message` state persisted for `id`, with its turn and detail.
    fn message_states(&self, id: &str) -> Vec<(MessageState, Option<String>, Option<String>)> {
        persisted(&self.actions)
            .into_iter()
            .filter_map(|event| match event {
                NativeEvent::Message {
                    message_id,
                    state,
                    turn_id,
                    detail,
                } if message_id == id => Some((state, turn_id, detail)),
                _ => None,
            })
            .collect()
    }
}

fn is_terminal_state(state: MessageState) -> bool {
    matches!(
        state,
        MessageState::Delivered
            | MessageState::Rejected
            | MessageState::DeliveryUnknown
            | MessageState::CancelledBeforeDelivery
    )
}

#[test]
fn start_sends_the_family_effort_model_id_before_the_prompt() {
    let mut machine = AcpMachine::new(config());
    let mut seen = machine.step(Input::Start);
    let init = request_id(&seen, "initialize");
    seen.extend(machine.step(ok(init, json!({ "protocolVersion": 1 }))));
    let new = request_id(&seen, "session/new");
    let answered = machine.step(ok(new, json!({ "sessionId": SESSION })));
    let set = request_id(&answered, "session/set_model");
    assert_eq!(
        requests(&answered, "session/set_model")[0]["params"]["modelId"],
        "gemini-helium-low"
    );
    let started = position(&answered, |a| {
        a == &Action::Persist(NativeEvent::ThreadStarted {
            thread_id: SESSION.into(),
        })
    });
    let set_send = position(
        &answered,
        |a| matches!(a, Action::Send(f) if f["method"] == "session/set_model"),
    );
    assert!(
        started.is_some() && started < set_send,
        "ThreadStarted must precede set_model: {answered:?}"
    );
    seen.extend(answered);
    assert!(
        requests(&seen, "session/prompt").is_empty(),
        "prompt sent before set_model answered: {seen:?}"
    );
    let answered = machine.step(ok(set, json!({})));
    let prompt = requests(&answered, "session/prompt");
    assert_eq!(prompt.len(), 1, "{answered:?}");
    assert_eq!(prompt[0]["params"]["prompt"][0]["text"], TASK);
    assert_eq!(prompt[0]["params"]["sessionId"], SESSION);
    let closed = machine.step(Input::TransportClosed);
    assert_eq!(
        teardown(&closed),
        Some((Outcome::Failed, CLOSED.to_string()))
    );
    assert!(machine.is_finished());
}

#[test]
fn report_is_the_text_after_the_last_tool_call() {
    let mut run = Started::new();
    run.step(chunk("Planning the parser."));
    run.step(tool_call("call_1"));
    run.step(chunk("All done."));
    let answered = run.step(ok(run.prompt, end_turn()));
    assert_eq!(
        report(&answered),
        Some(("All done.".to_string(), true)),
        "{answered:?}"
    );
    let (outcome, reason) = teardown(&answered).expect("a teardown");
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");
}

#[test]
fn usage_maps_each_field_after_the_turn_completed() {
    let mut run = Started::new();
    let turn_id = turn(run.prompt);
    assert!(
        persisted(&run.actions).contains(&NativeEvent::TurnStarted {
            turn_id: turn_id.clone()
        }),
        "{:?}",
        run.actions
    );
    run.step(chunk("All done."));
    let events = persisted(&run.step(ok(run.prompt, end_turn())));
    let expected = NativeEvent::Usage {
        child: None,
        turn_id: turn_id.clone(),
        model: "gemini-helium".into(),
        effort: "low".into(),
        input: 15122,
        cache_read: 17133,
        cache_write: 0,
        output: 188,
        thought: 81,
    };
    let usage = events.iter().position(|e| e == &expected);
    let completed = events.iter().position(|e| {
        e == &NativeEvent::TurnCompleted {
            turn_id: turn_id.clone(),
            status: "end_turn".into(),
        }
    });
    assert!(usage.is_some(), "no matching Usage event in {events:?}");
    assert!(
        completed.is_some() && completed < usage,
        "Usage must follow TurnCompleted: {events:?}"
    );
}

#[test]
fn preempted_prompt_answer_does_not_finish_the_run() {
    let mut run = Started::new();
    let first = run.prompt;
    let steered = run.step(steer("m1", "Also add tests."));
    let second = request_id(&steered, "session/prompt");
    assert_ne!(second, first);
    let answered = run.step(ok(first, end_turn()));
    let superseded = NativeEvent::TurnCompleted {
        turn_id: turn(first),
        status: "superseded".into(),
    };
    assert!(persisted(&answered).contains(&superseded), "{answered:?}");
    assert_eq!(
        teardown(&answered),
        None,
        "a superseded answer ended the run"
    );
    assert_eq!(
        report(&answered),
        None,
        "a superseded answer stored a report"
    );
    assert!(!run.machine.is_finished());
    let finished = run.step(ok(second, end_turn()));
    let (outcome, reason) = teardown(&finished).expect("a teardown");
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");
}

#[test]
fn steer_is_delivered_by_the_superseded_answer() {
    let mut run = Started::new();
    let first = run.prompt;
    let steered = run.step(steer("m1", "Also add tests."));
    let second = request_id(&steered, "session/prompt");
    let states: Vec<MessageState> = run.message_states("m1").into_iter().map(|s| s.0).collect();
    assert!(states.contains(&MessageState::Dispatching), "{steered:?}");
    assert!(
        !states.contains(&MessageState::Delivered),
        "Delivered before agy answered: {steered:?}"
    );
    run.step(ok(first, end_turn()));
    let delivered: Vec<_> = run
        .message_states("m1")
        .into_iter()
        .filter(|s| s.0 == MessageState::Delivered)
        .collect();
    assert_eq!(delivered.len(), 1, "{:?}", run.actions);
    assert_eq!(delivered[0].1, Some(turn(second)));
}

#[test]
fn cancel_waits_for_the_prompt_answer() {
    let mut run = Started::new();
    let actions = run.step(Input::Cancel {
        reason: "operator stop".into(),
    });
    let requested = NativeEvent::CancelRequested {
        reason: "operator stop".into(),
    };
    assert!(persisted(&actions).contains(&requested), "{actions:?}");
    let cancel = requests(&actions, "session/cancel");
    assert_eq!(cancel.len(), 1, "{actions:?}");
    assert!(
        cancel[0].get("id").is_none_or(Value::is_null),
        "session/cancel is a notification"
    );
    assert_eq!(cancel[0]["params"]["sessionId"], SESSION);
    assert!(actions.contains(&Action::ArmGrace), "{actions:?}");
    assert_eq!(
        teardown(&actions),
        None,
        "cancel tore down before agy answered"
    );
    let answered = run.step(ok(run.prompt, cancelled()));
    assert_eq!(
        teardown(&answered),
        Some((Outcome::Cancelled, "operator stop".to_string()))
    );
}

#[test]
fn handoff_prompt_is_sent_only_after_the_cancelled_answer() {
    let mut run = Started::new();
    run.step(chunk("Working on a."));
    let expired = run.step(Input::Deadline);
    assert!(
        persisted(&expired).contains(&NativeEvent::DeadlineExpired),
        "{expired:?}"
    );
    assert_eq!(requests(&expired, "session/cancel").len(), 1, "{expired:?}");
    assert!(expired.contains(&Action::ArmGrace), "{expired:?}");
    assert!(
        requests(&expired, "session/prompt").is_empty(),
        "hand-off sent before the answer"
    );
    let answered = run.step(ok(run.prompt, cancelled()));
    let handoff = request_id(&answered, "session/prompt");
    let frame = requests(&answered, "session/prompt")[0];
    assert_eq!(frame["params"]["prompt"][0]["text"], HANDOFF_PROMPT);
    assert!(answered.contains(&Action::ArmHandoff), "{answered:?}");
    assert_eq!(teardown(&answered), None);
    run.step(chunk("Finished: a. Remaining: b."));
    let finished = run.step(ok(handoff, end_turn()));
    let text = "TIMED OUT: partial work\n\nFinished: a. Remaining: b.".to_string();
    assert_eq!(report(&finished), Some((text, false)), "{finished:?}");
    assert_eq!(teardown(&finished).map(|t| t.0), Some(Outcome::TimedOut));
}

#[test]
fn permission_request_is_answered_with_the_reject_option() {
    let mut run = Started::new();
    let actions = run.step(Input::Frame(Incoming::ServerRequest {
        id: json!("1"),
        method: "session/request_permission".into(),
        params: json!({
            "sessionId": SESSION,
            "toolCall": { "toolCallId": "call_1" },
            "options": [
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" },
            ],
        }),
    }));
    let reply = position(
        &actions,
        |a| matches!(a, Action::Send(f) if f["id"] == json!("1")),
    )
    .unwrap_or_else(|| panic!("no reply to request 1: {actions:?}"));
    let Action::Send(frame) = &actions[reply] else {
        unreachable!()
    };
    assert_eq!(
        frame["result"],
        json!({ "outcome": { "outcome": "selected", "optionId": "deny" } })
    );
    let refused = Action::Persist(NativeEvent::ServerRequestRefused {
        method: "session/request_permission".into(),
    });
    let persisted_at = position(&actions, |a| a == &refused);
    assert!(persisted_at.is_some_and(|at| at > reply), "{actions:?}");
}

#[test]
fn refused_steer_keeps_the_older_prompts_text() {
    let mut run = Started::new();
    let first = run.prompt;
    run.step(chunk("Part one."));
    let steered = run.step(steer("m1", "Also add tests."));
    let second = request_id(&steered, "session/prompt");
    run.step(chunk("Part two."));
    run.step(err(second, "busy"));
    let finished = run.step(ok(first, end_turn()));
    let terminal: Vec<_> = run
        .message_states("m1")
        .into_iter()
        .filter(|s| is_terminal_state(s.0))
        .collect();
    assert_eq!(terminal.len(), 1, "{:?}", run.actions);
    assert_eq!(terminal[0].0, MessageState::Rejected);
    assert!(
        terminal[0].2.as_deref().is_some_and(|d| d.contains("busy")),
        "{terminal:?}"
    );
    assert_eq!(
        report(&finished),
        Some(("Part one.Part two.".to_string(), true)),
        "{finished:?}"
    );
    assert_eq!(teardown(&finished).map(|t| t.0), Some(Outcome::Succeeded));
}

#[test]
fn late_refusal_keeps_the_held_answer() {
    let mut run = Started::new();
    let first = run.prompt;
    run.step(chunk("Plan done."));
    let steered = run.step(steer("m1", "Also add tests."));
    let second = request_id(&steered, "session/prompt");
    run.step(ok(first, end_turn()));
    let finished = run.step(err(second, "busy"));
    let states: Vec<MessageState> = run.message_states("m1").into_iter().map(|s| s.0).collect();
    let delivered = states
        .iter()
        .filter(|s| **s == MessageState::Delivered)
        .count();
    assert_eq!(delivered, 1, "{states:?}");
    assert!(!states.contains(&MessageState::Rejected), "{states:?}");
    let usages = persisted(&run.actions)
        .into_iter()
        .filter(|e| matches!(e, NativeEvent::Usage { turn_id, .. } if *turn_id == turn(first)))
        .count();
    assert_eq!(usages, 1, "{:?}", run.actions);
    assert_eq!(
        report(&run.actions),
        Some(("Plan done.".to_string(), true)),
        "{:?}",
        run.actions
    );
    assert_eq!(
        teardown(&finished).map(|t| t.0),
        Some(Outcome::Succeeded),
        "{finished:?}"
    );
}

#[test]
fn report_text_is_bounded() {
    let mut run = Started::new();
    let piece = "a".repeat(512 * 1024);
    for _ in 0..12 {
        run.step(chunk(&piece));
    }
    let answered = run.step(ok(run.prompt, end_turn()));
    let (text, complete) = report(&answered).expect("a stored report");
    assert!(!complete, "a truncated report is stored incomplete");
    assert!(
        text.len() <= MAX_TEXT + 256,
        "report is {} bytes",
        text.len()
    );
    assert!(text.len() < 4_194_304);
    let marker = "[report truncated: loom kept the first 1048576 bytes]";
    assert!(
        text.trim_end().ends_with(marker),
        "no truncation marker at the end"
    );
    let (outcome, reason) = teardown(&answered).expect("a teardown");
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");
    assert!(reason.contains("report truncated"), "reason: {reason}");
}
