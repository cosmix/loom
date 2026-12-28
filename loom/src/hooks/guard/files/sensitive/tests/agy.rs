//! The guard through the entry points: agy's protocol and the tagged stderr line.

use std::io::{Cursor, Read};
use std::time::Duration;

use serde_json::{json, Value};

use super::{Project, NAME};
use crate::hooks::guard::entry::{self, Wire};
use crate::user_config::redirect_user_config;

/// The stdout of an agy run, which must exit 0 and leave stderr empty.
fn agy(stdin: impl Read + Send + 'static) -> String {
    let empty = tempfile::tempdir().unwrap();
    let _config = redirect_user_config(empty.path().join("config.toml"));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = entry::run_agy(stdin, &|_| None, &mut out, &mut err);
    assert_eq!((code, err.as_slice()), (0, &b""[..]));
    String::from_utf8(out).unwrap()
}

/// The reason of a refusal holding exactly the keys agy accepts.
#[track_caller]
fn reason(out: &str) -> String {
    let answer: Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("no JSON: {out:?}"));
    let object = answer.as_object().unwrap();
    assert_eq!(object.len(), 2, "{out}");
    assert_eq!(object["decision"], "deny");
    object["reason"].as_str().unwrap().to_owned()
}

fn call(project: &Project, name: &str, args: Value) -> String {
    let payload = json!({
        "cwd": project.root,
        "hookEventName": "PreToolUse",
        "toolCall": {"name": name, "args": args},
        "workspacePaths": [project.root],
    });
    agy(Cursor::new(payload.to_string().into_bytes()))
}

#[test]
fn a_sensitive_call_is_denied_on_stdout() {
    let project = Project::new();
    let env = project.root.join(".env").display().to_string();
    for (name, args) in [
        ("read_file", json!({"Path": env})),
        ("view_file", json!({"AbsolutePath": env})),
        ("anything", json!({"AbsolutePath": format!("file://{env}")})),
        ("replace_file_content", json!({"TargetFile": env})),
        ("write_to_file", json!({"TargetFile": env})),
        ("grep_search", json!({"SearchPath": ".env", "Query": "KEY"})),
        ("copy", json!({"Path": "README.md", "TargetFile": env})),
        ("run_command", json!({"CommandLine": "cat .env"})),
        (
            "run_command",
            json!({"CommandLine": "cat ../.env", "Cwd": "src"}),
        ),
    ] {
        let reason = reason(&call(&project, name, args.clone()));
        assert!(
            reason.starts_with("[sensitive-files/sensitive-file] "),
            "{reason}"
        );
        assert!(
            reason.contains(".env") && reason.contains("Ask the user"),
            "{args}: {reason}"
        );
        assert!(!reason.contains("KEY=fake"), "{reason}");
    }
}

#[test]
fn an_allowed_call_prints_nothing() {
    let project = Project::new();
    for (name, args) in [
        ("read_file", json!({"Path": "src/main.rs"})),
        ("write_to_file", json!({"TargetFile": "src/.env"})),
        ("create_file", json!({"Path": "src/.env"})),
        ("list_dir", json!({"DirectoryPath": "."})),
        (
            "run_command",
            json!({"CommandLine": "touch x", "WaitMsBeforeAsync": 5000}),
        ),
        ("run_command", json!({"CommandLine": "echo \"oops"})),
        ("search_web", json!({"query": ".env"})),
        ("no_args", Value::Null),
    ] {
        assert_eq!(call(&project, name, args.clone()), "", "{name} {args}");
    }
}

/// A stdin held open past the read deadline.
struct Stall;

impl Read for Stall {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(Duration::from_secs(3));
        Ok(0)
    }
}

#[test]
fn an_unreadable_payload_is_denied_on_stdout() {
    for raw in [
        "",
        "{",
        "[]",
        "{}",
        r#"{"toolCall":{}}"#,
        r#"{"toolCall":{"name":""}}"#,
        r#"{"toolCall":{"name":"read_file","args":"x"}}"#,
        r#"{"toolCall":{"name":"run_command","args":{"CommandLine":7}}}"#,
    ] {
        let reason = reason(&agy(Cursor::new(raw.as_bytes().to_vec())));
        assert!(
            reason.starts_with("[sensitive-files/bad-payload] "),
            "{raw}: {reason}"
        );
    }
    assert!(reason(&agy(Stall)).contains("bad-payload"));
}

#[test]
fn an_unparsable_command_is_denied_on_stdout() {
    let project = Project::new();
    let out = call(
        &project,
        "run_command",
        json!({"CommandLine": "cat .env \"oops"}),
    );
    assert!(
        reason(&out).starts_with("[sensitive-files/unparsed] "),
        "{out}"
    );
}

/// The text the watchdog writes: it exits the process, so only its text can be
/// read here.
#[test]
fn an_overrun_is_a_deny_for_agy_and_a_tag_line_otherwise() {
    let message = " LOOM: BLOCKED - the guard ran past its deadline";
    let agy = Wire::Agy.refusal(NAME, "internal", message);
    assert_eq!(agy.matches('\n').count(), 1);
    assert_eq!(reason(&agy), format!("[sensitive-files/internal]{message}"));
    assert_eq!(
        Wire::Hook.refusal(NAME, "internal", message),
        format!("[sensitive-files/internal]{message}\n")
    );
}

#[test]
fn the_hook_form_tags_stderr_and_exits_two() {
    let project = Project::new();
    let empty = tempfile::tempdir().unwrap();
    let _config = redirect_user_config(empty.path().join("config.toml"));
    let run = |payload: String| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let stdin = Cursor::new(payload.into_bytes());
        let code = entry::run(NAME, stdin, &|_| None, &mut out, &mut err);
        assert!(out.is_empty());
        (code, String::from_utf8(err).unwrap())
    };
    let read =
        json!({"tool_name": "Read", "tool_input": {"file_path": ".env"}, "cwd": project.root});
    let (code, err) = run(read.to_string());
    assert_eq!(code, 2);
    assert!(
        err.starts_with("[sensitive-files/sensitive-file] LOOM: BLOCKED - "),
        "{err}"
    );
    assert!(
        err.contains("add the file to guard.sensitive_files_allow in `loom config`"),
        "{err}"
    );
    let (code, err) = run(String::new());
    assert_eq!(code, 2);
    assert!(err.starts_with("[sensitive-files/bad-payload] "), "{err}");
}
