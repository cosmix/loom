//! Reading the PreToolUse payload from stdin.

use std::io::Read;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

/// The largest payload read; more is a bad payload.
const MAX_PAYLOAD_BYTES: u64 = 1024 * 1024;

/// How long the payload may take to arrive in full. Claude Code closes stdin
/// once the payload is written, so a stdin held open is a bad payload.
pub(super) const READ_DEADLINE: Duration = Duration::from_secs(1);

/// The payload when it arrives within the deadline and size bound, is a JSON
/// object and holds a non-empty string `tool_name`.
pub(super) fn read(stdin: impl Read + Send + 'static) -> Option<Value> {
    decode(&read_bounded(stdin, READ_DEADLINE)?)
}

/// At most `MAX_PAYLOAD_BYTES` read on a helper thread; `None` when the
/// reader fails, overflows or reaches no EOF before `deadline`. A reader
/// blocked past the deadline keeps its thread until the process exits.
pub(super) fn read_bounded(
    stdin: impl Read + Send + 'static,
    deadline: Duration,
) -> Option<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut raw = Vec::new();
        let result = stdin
            .take(MAX_PAYLOAD_BYTES + 1)
            .read_to_end(&mut raw)
            .map(|_| raw);
        // The receiver is gone once the deadline passed; nothing waits for this.
        let _ = sender.send(result);
    });
    let raw = receiver.recv_timeout(deadline).ok()?.ok()?;
    (raw.len() as u64 <= MAX_PAYLOAD_BYTES).then_some(raw)
}

/// `raw` as a JSON object with a non-empty string `tool_name`.
pub(super) fn decode(raw: &[u8]) -> Option<Value> {
    let payload: Value = serde_json::from_slice(raw).ok()?;
    let named = payload
        .get("tool_name")
        .and_then(Value::as_str)
        .is_some_and(|name| !name.is_empty());
    (payload.is_object() && named).then_some(payload)
}
