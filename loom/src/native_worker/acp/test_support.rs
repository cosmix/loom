use super::*;
use crate::native_worker::model::{ControlMessage, Delivery, MessageState};
use serde_json::json;

pub(super) const SESSION: &str = "s-1";
pub(super) const TASK: &str = "Implement the task";

pub(super) fn config() -> AcpConfig {
    AcpConfig {
        cwd: PathBuf::from("/worktree"),
        model: "gemini-helium".into(),
        effort: "high".into(),
        task_text: TASK.into(),
        client_version: "test-version".into(),
        subagents: false,
    }
}

pub(super) fn ok(id: u64, value: Value) -> Input {
    Input::Frame(Incoming::Response {
        id,
        result: Ok(value),
    })
}

pub(super) fn err_code(id: u64, code: i64, message: &str) -> Input {
    Input::Frame(Incoming::Response {
        id,
        result: Err(RpcError {
            code,
            message: message.into(),
        }),
    })
}

pub(super) fn err(id: u64, message: &str) -> Input {
    err_code(id, -32000, message)
}

pub(super) fn update(update: Value) -> Input {
    Input::Frame(Incoming::Notification {
        method: "session/update".into(),
        params: json!({ "sessionId": SESSION, "update": update }),
    })
}

pub(super) fn chunk(text: &str) -> Input {
    update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
    }))
}

pub(super) fn tool_call(id: &str) -> Input {
    update(json!({ "sessionUpdate": "tool_call", "toolCallId": id, "status": "pending" }))
}

pub(super) fn end_turn() -> Value {
    json!({
        "stopReason": "end_turn",
        "usage": {
            "inputTokens": 10, "outputTokens": 5, "cachedReadTokens": 3,
            "cachedWriteTokens": 1, "thoughtTokens": 2, "totalTokens": 18,
        },
    })
}

pub(super) fn stopped(reason: &str) -> Value {
    json!({ "stopReason": reason })
}

pub(super) fn steer(id: &str, text: &str) -> Input {
    Input::Control(ControlMessage {
        message_id: id.into(),
        delivery: Delivery::Steer,
        text: text.into(),
        sha256: crate::utils::sha256_hex(text.as_bytes()),
        accepted_at: chrono::DateTime::from_timestamp(0, 0).unwrap(),
    })
}

pub(super) fn next_turn(id: &str, text: &str) -> Input {
    let Input::Control(mut message) = steer(id, text) else {
        unreachable!()
    };
    message.delivery = Delivery::NextTurn;
    Input::Control(message)
}

/// The request ids startup uses: initialize 1, session/new 2, set_model 3,
/// so the task prompt is request 4 with turn id "p4".
pub(super) const TASK_PROMPT: u64 = 4;

/// A machine whose task prompt (request 4) is running, and every action so far.
pub(super) fn running() -> (AcpMachine, Vec<Action>) {
    let mut machine = AcpMachine::new(config());
    let mut actions = machine.step(Input::Start);
    actions.extend(machine.step(ok(1, json!({ "protocolVersion": 1 }))));
    actions.extend(machine.step(ok(2, json!({ "sessionId": SESSION }))));
    actions.extend(machine.step(ok(3, json!({}))));
    assert_eq!(prompt_ids(&actions), vec![TASK_PROMPT], "{actions:?}");
    (machine, actions)
}

/// Request ids of every session/prompt among `actions`.
pub(super) fn prompt_ids(actions: &[Action]) -> Vec<u64> {
    sent_all(actions, "session/prompt")
        .iter()
        .filter_map(|frame| frame["id"].as_u64())
        .collect()
}

pub(super) fn sent_all<'a>(actions: &'a [Action], method: &str) -> Vec<&'a Value> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send(frame) if frame["method"] == method => Some(frame),
            _ => None,
        })
        .collect()
}

pub(super) fn methods(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send(frame) => frame["method"].as_str().map(str::to_owned),
            _ => None,
        })
        .collect()
}

pub(super) fn persisted(actions: &[Action]) -> Vec<NativeEvent> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Persist(event) => Some(event.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn teardown(actions: &[Action]) -> Option<(Outcome, String)> {
    actions.iter().find_map(|action| match action {
        Action::Teardown { outcome, reason } => Some((*outcome, reason.clone())),
        _ => None,
    })
}

pub(super) fn report(actions: &[Action]) -> Option<(String, bool)> {
    actions.iter().find_map(|action| match action {
        Action::StoreReport { text, complete } => Some((text.clone(), *complete)),
        _ => None,
    })
}

pub(super) fn completed(turn: &str, status: &str) -> NativeEvent {
    NativeEvent::TurnCompleted {
        turn_id: turn.into(),
        status: status.into(),
    }
}

pub(super) fn usage_count(actions: &[Action], turn: &str) -> usize {
    persisted(actions)
        .iter()
        .filter(|event| matches!(event, NativeEvent::Usage { turn_id, .. } if turn_id == turn))
        .count()
}

/// Every `Message` state persisted for `id`, with its turn and detail.
pub(super) fn message_states(
    actions: &[Action],
    id: &str,
) -> Vec<(MessageState, Option<String>, Option<String>)> {
    persisted(actions)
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

/// The terminal states persisted for `message_id`.
pub(super) fn terminal_states(actions: &[Action], message_id: &str) -> Vec<MessageState> {
    message_states(actions, message_id)
        .into_iter()
        .map(|(state, _, _)| state)
        .filter(|state| {
            matches!(
                state,
                MessageState::Delivered
                    | MessageState::Rejected
                    | MessageState::DeliveryUnknown
                    | MessageState::CancelledBeforeDelivery
            )
        })
        .collect()
}
