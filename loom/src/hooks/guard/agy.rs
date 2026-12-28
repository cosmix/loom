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

/// Arguments that name the file or directory a tool works on, or the source of
/// a move. The tool names and arguments agy sends differ from the documented
/// ones (`read_file` with `Path`, documented as `view_file` with
/// `AbsolutePath`), so a file tool is known by its argument.
const PATH_ARGS: &[&str] = &[
    "Path",
    "AbsolutePath",
    "TargetFile",
    "FilePath",
    "File",
    "SearchPath",
    "DirectoryPath",
    "SearchDirectory",
    "SourcePath",
    "OldPath",
];

/// Arguments that name where a tool puts a file.
const DESTINATION_ARGS: &[&str] = &["DestinationPath", "NewPath", "TargetPath"];

/// Arguments that carry the whole new text of a file.
const CONTENT_ARGS: &[&str] = &["CodeContent", "FileContent", "Content"];

/// What a tool does to the file it names, told by the tool's name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Read,
    /// A search that prints the lines it finds.
    Search,
    Write,
    Edit,
    Delete,
    Move,
    Copy,
}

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
    let action = action(name);
    let named = |keys: &'static [&'static str]| {
        keys.iter()
            .filter_map(|key| Some((*key, args.get(*key)?.as_str()?)))
    };
    let call = |path: &str, (tool, mut input): (&str, Value)| {
        let key = if tool == "Grep" { "path" } else { "file_path" };
        input[key] = json!(path.strip_prefix("file://").unwrap_or(path));
        guard_payload(sent, tool, input, dir.map(Path::new))
    };
    let sources = named(PATH_ARGS).map(|(key, path)| {
        // `copy` with a `TargetFile` names its destination there.
        let copied_to = action == Action::Copy && key == "TargetFile";
        call(
            path,
            if copied_to {
                ("Write", json!({}))
            } else {
                input(action, args)
            },
        )
    });
    // What a destination receives is not in the payload.
    let destinations = named(DESTINATION_ARGS).map(|(_, path)| call(path, ("Write", json!({}))));
    Some(sources.chain(destinations).collect())
}

fn action(name: &str) -> Action {
    let name = name.to_ascii_lowercase();
    let holds = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if holds(&["delete", "remove"]) {
        Action::Delete
    } else if holds(&["move", "rename"]) {
        Action::Move
    } else if holds(&["copy"]) {
        Action::Copy
    } else if holds(&["replace", "edit"]) {
        Action::Edit
    } else if name.starts_with("write_") || name.starts_with("create_") {
        Action::Write
    } else if holds(&["grep"]) {
        Action::Search
    } else {
        Action::Read
    }
}

/// The guard's tool for `action` with its input, but for the path.
fn input(action: Action, args: &Map<String, Value>) -> (&'static str, Value) {
    match action {
        Action::Read | Action::Copy => ("Read", json!({})),
        Action::Search => {
            let mut input = json!({"pattern": args.get("Query"), "output_mode": "content"});
            if let Some(globs) = args.get("Includes").and_then(globs) {
                input["glob"] = json!(globs);
            }
            ("Grep", input)
        }
        // The file leaves its path either way.
        Action::Delete | Action::Move => ("Write", json!({"content": ""})),
        Action::Write => {
            let content = CONTENT_ARGS.iter().find_map(|key| args.get(*key)?.as_str());
            let empty = args.get("EmptyFile") == Some(&Value::Bool(true));
            match content.or(empty.then_some("")) {
                Some(content) => ("Write", json!({ "content": content })),
                None => ("Write", json!({})),
            }
        }
        Action::Edit => match args.get("ReplacementChunks").and_then(Value::as_array) {
            Some(chunks) => {
                let edits: Vec<Value> = chunks.iter().map(replacement).collect();
                ("MultiEdit", json!({ "edits": edits }))
            }
            None => ("Edit", replacement(&Value::Object(args.clone()))),
        },
    }
}

/// The globs of one text or a list, separated as Claude Code's Grep tool takes them.
fn globs(includes: &Value) -> Option<String> {
    let globs = match includes {
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => includes.as_str()?.to_owned(),
    };
    Some(globs).filter(|globs| !globs.is_empty())
}

/// One replacement as Claude Code's Edit tool spells it; an absent text is null.
fn replacement(change: &Value) -> Value {
    json!({
        "old_string": change["TargetContent"],
        "new_string": change["ReplacementContent"],
        "replace_all": change["AllowMultiple"],
    })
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
