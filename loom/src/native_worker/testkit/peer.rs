//! A scripted provider peer (codex app-server or agy acp): answers named client
//! requests, then replays queued raw lines through the real frame reader, then
//! goes silent or closes.

use std::collections::VecDeque;
use std::io::{self, Cursor};
use std::time::Duration;

use serde_json::{json, Value};

use super::clock::SteppingClock;
use super::{THREAD, TURN};
use crate::native_worker::model::MAX_FRAME_BYTES;
use crate::native_worker::protocol::frame::{read_frame, FrameError, Transport};

/// Polls after which the peer panics: a loop still polling by then never ends.
const MAX_POLLS: usize = 200_000;

/// What the peer does once every answer was given and every line was read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// `recv` times out from then on, and the armed clock starts moving.
    Silent,
    /// `recv` reports end of stream from then on.
    Close,
}

/// The ACP session id the agy peer hands out.
#[allow(dead_code)]
pub(crate) const SESSION: &str = "sess-runtime";

/// One answered `session/prompt` of the agy peer: `updates` first, then the
/// answer with `stop_reason`. A `"cancelled"` answer is held until the loop
/// sends `session/cancel`, as agy answers a cancelled prompt.
#[allow(dead_code)]
pub(crate) struct AcpPrompt {
    pub(crate) updates: Vec<Vec<u8>>,
    pub(crate) stop_reason: &'static str,
}

struct Answer {
    method: &'static str,
    /// The answer frame without its `id`: a `result` or an `error` member.
    reply: Value,
    then: Vec<Vec<u8>>,
    /// The answer follows `then` (ACP prompt answers end their turn), else precedes it.
    answer_last: bool,
    /// Held until the loop sends `session/cancel`.
    held: bool,
}

pub(crate) struct ScriptedPeer {
    answers: Vec<Answer>,
    queue: VecDeque<Vec<u8>>,
    end: End,
    clock: Option<SteppingClock>,
    polls: usize,
    /// Held answers to requests already sent, with the request id.
    parked: Vec<(Value, Answer)>,
    /// Every frame the loop sent, in order.
    pub(crate) sent: Vec<Value>,
}

impl ScriptedPeer {
    /// A peer that answers `initialize`, `thread/start` and `turn/start`, then
    /// delivers `after_turn_start` and ends as `end`.
    pub(crate) fn through_turn_start(after_turn_start: Vec<Vec<u8>>, end: End) -> Self {
        let mut peer = Self::empty(end);
        peer.answer("initialize", json!({ "userAgent": "codex" }), Vec::new());
        peer.answer(
            "thread/start",
            json!({ "thread": { "id": THREAD } }),
            Vec::new(),
        );
        peer.answer(
            "turn/start",
            json!({ "turn": { "id": TURN } }),
            after_turn_start,
        );
        peer
    }

    /// An agy acp peer: answers `initialize`, `session/new` (with [`SESSION`]),
    /// `session/set_model`, then each `session/prompt` in order with its updates
    /// followed by the answer carrying the request's id, a stop reason and usage.
    #[allow(dead_code)]
    pub(crate) fn acp(prompts: Vec<AcpPrompt>, end: End) -> Self {
        let mut peer = Self::empty(end);
        let init = json!({ "protocolVersion": 1, "agentCapabilities": {} });
        peer.acp_answer("initialize", init, Vec::new(), false);
        peer.acp_answer(
            "session/new",
            json!({ "sessionId": SESSION }),
            Vec::new(),
            false,
        );
        peer.acp_answer("session/set_model", json!({}), Vec::new(), false);
        for prompt in prompts {
            let held = prompt.stop_reason == "cancelled";
            let result = json!({ "stopReason": prompt.stop_reason, "usage": acp_usage() });
            peer.acp_answer("session/prompt", result, prompt.updates, held);
        }
        peer
    }

    /// Answers the first pending `method` request with a JSON-RPC error instead.
    #[allow(dead_code)]
    pub(crate) fn refusing(mut self, method: &str, code: i64, message: &str) -> Self {
        let answer = self
            .answers
            .iter_mut()
            .find(|a| a.method == method)
            .expect("a scripted answer to refuse");
        let error = json!({ "code": code, "message": message });
        answer.reply = json!({ "jsonrpc": "2.0", "error": error });
        self
    }

    fn empty(end: End) -> Self {
        Self {
            answers: Vec::new(),
            queue: VecDeque::new(),
            end,
            clock: None,
            polls: 0,
            parked: Vec::new(),
            sent: Vec::new(),
        }
    }

    fn answer(&mut self, method: &'static str, result: Value, then: Vec<Vec<u8>>) {
        self.answers.push(Answer {
            method,
            reply: json!({ "result": result }),
            then,
            answer_last: false,
            held: false,
        });
    }

    fn acp_answer(&mut self, method: &'static str, result: Value, then: Vec<Vec<u8>>, held: bool) {
        self.answers.push(Answer {
            method,
            reply: json!({ "jsonrpc": "2.0", "result": result }),
            then,
            answer_last: true,
            held,
        });
    }

    fn deliver(&mut self, id: Value, answer: Answer) {
        let mut reply = answer.reply;
        reply["id"] = id;
        if answer.answer_last {
            self.queue.extend(answer.then);
            self.queue.push_back(line(&reply));
        } else {
            self.queue.push_back(line(&reply));
            self.queue.extend(answer.then);
        }
    }

    /// Arms `clock` when the peer goes silent.
    pub(crate) fn arming(mut self, clock: &SteppingClock) -> Self {
        self.clock = Some(clock.clone());
        self
    }

    /// The `method` of every request or notification the loop sent.
    pub(crate) fn sent_methods(&self) -> Vec<&str> {
        self.sent
            .iter()
            .filter_map(|frame| frame.get("method").and_then(Value::as_str))
            .collect()
    }

    fn ended(&mut self) -> Result<Option<Value>, FrameError> {
        match self.end {
            End::Silent => {
                if let Some(clock) = &self.clock {
                    clock.arm();
                }
                Ok(None)
            }
            End::Close => Err(FrameError::Eof),
        }
    }
}

impl Transport for ScriptedPeer {
    fn send(&mut self, frame: &Value) -> io::Result<()> {
        self.sent.push(frame.clone());
        let method = frame.get("method").and_then(Value::as_str);
        if method == Some("session/cancel") {
            for (id, answer) in std::mem::take(&mut self.parked) {
                self.deliver(id, answer);
            }
        }
        let (Some(id), Some(method)) = (frame.get("id"), method) else {
            return Ok(());
        };
        if let Some(index) = self.answers.iter().position(|a| a.method == method) {
            let answer = self.answers.remove(index);
            if answer.held {
                self.parked.push((id.clone(), answer));
            } else {
                self.deliver(id.clone(), answer);
            }
        }
        Ok(())
    }

    fn recv(&mut self, _timeout: Duration) -> Result<Option<Value>, FrameError> {
        self.polls += 1;
        assert!(
            self.polls <= MAX_POLLS,
            "the loop polled the peer {MAX_POLLS} times without ending"
        );
        if let Some(raw) = self.queue.pop_front() {
            return read_frame(&mut Cursor::new(raw), MAX_FRAME_BYTES).map(Some);
        }
        if !self.parked.is_empty() {
            // Waiting for the loop's `session/cancel`: time has to move for it.
            if let Some(clock) = &self.clock {
                clock.arm();
            }
            return Ok(None);
        }
        if self.answers.is_empty() {
            return self.ended();
        }
        Ok(None)
    }
}

/// One frame as the provider writes it: compact JSON and a newline.
pub(crate) fn line(frame: &Value) -> Vec<u8> {
    let mut raw = serde_json::to_vec(frame).expect("serialize frame");
    raw.push(b'\n');
    raw
}

/// The usage of every scripted ACP prompt answer.
fn acp_usage() -> Value {
    json!({
        "inputTokens": 15122, "outputTokens": 188, "cachedReadTokens": 17133,
        "cachedWriteTokens": 0, "thoughtTokens": 81, "totalTokens": 32443,
    })
}

/// A `session/update` notification of [`SESSION`] carrying `update`.
fn acp_update(update: Value) -> Vec<u8> {
    line(&json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": { "sessionId": SESSION, "update": update },
    }))
}

/// A `session/update` `agent_message_chunk` with `text`.
#[allow(dead_code)]
pub(crate) fn acp_chunk(text: &str) -> Vec<u8> {
    acp_update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
    }))
}

/// A `session/update` `tool_call` with `id`.
#[allow(dead_code)]
pub(crate) fn acp_tool_call(id: &str) -> Vec<u8> {
    acp_update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": id,
        "title": "Run a command",
        "kind": "execute",
        "status": "pending",
    }))
}

/// `item/completed` carrying an `agentMessage` of the scripted turn.
pub(crate) fn agent_message(id: &str, text: &str, phase: &str) -> Vec<u8> {
    line(&json!({
        "method": "item/completed",
        "params": {
            "threadId": THREAD,
            "turnId": TURN,
            "item": { "type": "agentMessage", "id": id, "text": text, "phase": phase },
        },
    }))
}

/// `turn/completed` for the scripted turn with `status`.
pub(crate) fn turn_completed(status: &str) -> Vec<u8> {
    line(&json!({
        "method": "turn/completed",
        "params": { "threadId": THREAD, "turn": { "id": TURN, "status": status } },
    }))
}
