//! The hook protocol of agy, the Google Antigravity CLI, measured on agy 1.6.4.
//!
//! A refusal is `{"decision":"deny","reason":".."}` on stdout with exit 0. A
//! hook that exits otherwise, or writes to stderr, lets the call run, so every
//! refusal goes to stdout. The object is parsed strictly: exactly those two
//! keys. An allowed call prints nothing, which leaves agy's own permission
//! checks in force; an "allow" answer would skip them.
//!
//! The context events (SessionStart, PreInvocation) answer with
//! [`inject`]'s shape; printing nothing injects nothing.

use std::io::Read;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::block_ledger::{json_object, json_string};
use super::payload;

/// Arguments that name the file or directory a tool works on. The tool names
/// and arguments agy sends differ from the documented ones (`read_file` with
/// `Path`, documented as `view_file` with `AbsolutePath`), so a file tool is
/// known by its argument.
const PATH_ARGS: &[&str] = &[
    "Path",
    "AbsolutePath",
    "TargetFile",
    "FilePath",
    "File",
    "SearchPath",
    "DirectoryPath",
    "SearchDirectory",
];

/// The calls to judge, in the shape every guard reads: one Bash call, one file
/// call per path argument, or none for a tool that names no file. `None` is a
/// payload that cannot be read.
pub(super) fn read(stdin: impl Read + Send + 'static) -> Option<Vec<Value>> {
    let raw = payload::read_bounded(stdin, payload::READ_DEADLINE)?;
    translate(&serde_json::from_slice(&raw).ok()?)
}

pub(super) fn translate(sent: &Value) -> Option<Vec<Value>> {
    let call = sent.get("toolCall")?;
    let name = call.get("name")?.as_str().filter(|name| !name.is_empty())?;
    let none = Map::new();
    let args = match call.get("args") {
        None | Some(Value::Null) => &none,
        Some(args) => args.as_object()?,
    };
    let dir = working_dir(sent);
    if let Some(command) = args.get("CommandLine") {
        let cwd = args.get("Cwd").and_then(Value::as_str);
        let cwd = cwd.map(|cwd| Path::new(dir.unwrap_or("")).join(cwd));
        let cwd = cwd.as_deref().or(dir.map(Path::new));
        let input = json!({"command": command.as_str()?});
        return Some(vec![guard_payload(sent, "Bash", input, cwd)]);
    }
    let tool = if name.starts_with("write_") || name.starts_with("create_") {
        "Write"
    } else {
        "Read"
    };
    let paths = PATH_ARGS.iter().filter_map(|key| args.get(*key)?.as_str());
    let calls = paths.map(|path| {
        let path = path.strip_prefix("file://").unwrap_or(path);
        guard_payload(sent, tool, json!({"file_path": path}), dir.map(Path::new))
    });
    Some(calls.collect())
}

/// The directory agy works in: the payload's `cwd`, else the first workspace.
/// The hook process's own directory is that of `hooks.json`, never the project.
pub(crate) fn working_dir(sent: &Value) -> Option<&str> {
    sent["cwd"]
        .as_str()
        .or_else(|| sent["workspacePaths"][0].as_str())
}

/// A payload of a context event, or `None` when stdin holds no JSON object
/// in time.
pub(crate) fn read_event(stdin: impl Read + Send + 'static) -> Option<Value> {
    let raw = payload::read_bounded(stdin, payload::READ_DEADLINE)?;
    serde_json::from_slice::<Value>(&raw)
        .ok()
        .filter(Value::is_object)
}

/// The answer that adds `text` to the conversation as a system message. agy
/// rejects the whole object for one unknown key.
pub(crate) fn inject(text: &str) -> String {
    let step = json!({"systemMessage": {"systemMessage": text}});
    json!({ "injectSteps": [step] }).to_string()
}

/// `session_id` is the conversation; `transcript_path` and the agent fields are
/// left out on purpose, so a guard reads an agy call as neither a loom
/// subagent nor a main agent.
fn guard_payload(sent: &Value, tool: &str, input: Value, cwd: Option<&Path>) -> Value {
    json!({
        "hook_event_name": sent["hookEventName"],
        "session_id": sent["conversationId"],
        "tool_name": tool,
        "tool_input": input,
        "cwd": cwd,
    })
}

/// The one-line refusal.
pub(super) fn deny(reason: &str) -> String {
    json_object(&[
        ("decision", json_string("deny")),
        ("reason", json_string(reason.trim())),
    ])
}
