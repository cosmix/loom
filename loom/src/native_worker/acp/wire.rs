//! Agent Client Protocol frames loom sends to `agy acp`, and the fields it reads
//! from agy's answers. Every frame carries `"jsonrpc": "2.0"`, which the Codex
//! builders in `protocol/wire.rs` omit.

use std::path::Path;

use serde_json::{json, Value};

/// The JSON-RPC error code and text loom answers every server request it does
/// not handle with; the same pair `protocol::policy::reply_for` gives an unknown
/// Codex method.
const UNSUPPORTED_CODE: i64 = -32601;
const UNSUPPORTED_MESSAGE: &str = "method not supported by loom native worker";

/// The only server request loom answers with a result.
pub(super) const PERMISSION_METHOD: &str = "session/request_permission";

pub(super) fn initialize(id: u64, client_version: &str, subagents: bool) -> Value {
    // ACP RFDs "subagents" and "token-usage" (read 2026-12-20): `{}` opts in to
    // child sessions; v1 sends per-call usage only to a client advertising
    // session.tokenUsage.
    let capabilities = if subagents {
        json!({"subagents": {}, "session": {"tokenUsage": {}}})
    } else {
        json!({})
    };
    json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": {
        "protocolVersion": 1,
        "clientCapabilities": capabilities,
        "clientInfo": {"name": "loom", "version": client_version}
    }})
}

pub(super) fn session_new(id: u64, cwd: &Path) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/new", "params": {
        "cwd": cwd.to_string_lossy(), "mcpServers": []
    }})
}

pub(super) fn set_model(id: u64, session_id: &str, model_id: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/set_model", "params": {
        "sessionId": session_id, "modelId": model_id
    }})
}

pub(super) fn prompt(id: u64, session_id: &str, texts: &[String]) -> Value {
    let blocks: Vec<Value> = texts
        .iter()
        .map(|text| json!({"type": "text", "text": text}))
        .collect();
    json!({"jsonrpc": "2.0", "id": id, "method": "session/prompt", "params": {
        "sessionId": session_id, "prompt": blocks
    }})
}

/// `session/cancel` is a notification: it has no id and gets no answer.
pub(super) fn cancel(session_id: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session_id}})
}

/// The answer to a server request: a permission request selects the first
/// `reject_once` option (or is cancelled when there is none); never an allow
/// option. Every other method is refused.
pub(super) fn server_reply(request_id: &Value, method: &str, params: &Value) -> Value {
    if method != PERMISSION_METHOD {
        return json!({"jsonrpc": "2.0", "id": request_id, "error": {
            "code": UNSUPPORTED_CODE, "message": UNSUPPORTED_MESSAGE
        }});
    }
    let reject = params["options"].as_array().and_then(|options| {
        options
            .iter()
            .find(|option| option["kind"] == "reject_once")
            .and_then(|option| option["optionId"].as_str())
    });
    let outcome = match reject {
        Some(option_id) => json!({"outcome": "selected", "optionId": option_id}),
        None => json!({"outcome": "cancelled"}),
    };
    json!({"jsonrpc": "2.0", "id": request_id, "result": {"outcome": outcome}})
}

pub(super) fn session_id(result: &Value) -> Option<String> {
    result["sessionId"].as_str().map(str::to_owned)
}

/// The `stopReason` of a prompt answer; "unknown" when absent.
pub(super) fn stop_reason(result: &Value) -> String {
    result["stopReason"]
        .as_str()
        .unwrap_or("unknown")
        .to_owned()
}

/// Token counts of one prompt, or of a turn so far; a missing field is 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PromptUsage {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub thought: u64,
}

impl PromptUsage {
    /// Field-wise `self - other`, each field saturating at 0.
    pub(super) fn minus(self, other: Self) -> Self {
        Self {
            input: self.input.saturating_sub(other.input),
            cache_read: self.cache_read.saturating_sub(other.cache_read),
            cache_write: self.cache_write.saturating_sub(other.cache_write),
            output: self.output.saturating_sub(other.output),
            thought: self.thought.saturating_sub(other.thought),
        }
    }

    /// Field-wise maximum.
    pub(super) fn max(self, other: Self) -> Self {
        Self {
            input: self.input.max(other.input),
            cache_read: self.cache_read.max(other.cache_read),
            cache_write: self.cache_write.max(other.cache_write),
            output: self.output.max(other.output),
            thought: self.thought.max(other.thought),
        }
    }

    pub(super) fn is_zero(self) -> bool {
        self == Self::default()
    }
}

fn usage_of(object: &Value) -> Option<PromptUsage> {
    let usage = object.as_object()?;
    let field = |name: &str| usage.get(name).and_then(Value::as_u64).unwrap_or(0);
    Some(PromptUsage {
        input: field("inputTokens"),
        cache_read: field("cachedReadTokens"),
        cache_write: field("cachedWriteTokens"),
        output: field("outputTokens"),
        thought: field("thoughtTokens"),
    })
}

pub(super) fn usage(result: &Value) -> Option<PromptUsage> {
    usage_of(result.get("usage")?)
}

/// What a `session/update` means to the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Update {
    /// Text of an `agent_message_chunk` whose content type is "text".
    Text(String),
    /// A `tool_call` or `tool_call_update`: the after-tool text starts afresh.
    Tool,
    /// A `usage_update` carrying the turn's cumulative usage so far.
    Usage(PromptUsage),
    Other,
}

/// The update a `session/update` notification for `session_id` carries;
/// another method or another session is `Other`.
pub(super) fn parse_update(method: &str, params: &Value, session_id: &str) -> Update {
    if method != "session/update" || params["sessionId"] != session_id {
        return Update::Other;
    }
    let update = &params["update"];
    match update["sessionUpdate"].as_str() {
        Some("agent_message_chunk") if update["content"]["type"] == "text" => {
            match update["content"]["text"].as_str() {
                Some(text) => Update::Text(text.to_owned()),
                None => Update::Other,
            }
        }
        Some("tool_call" | "tool_call_update") => Update::Tool,
        Some("usage_update") => usage_of(&update["_meta"]["antigravity"]["turnUsage"])
            .map_or(Update::Other, Update::Usage),
        _ => Update::Other,
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
