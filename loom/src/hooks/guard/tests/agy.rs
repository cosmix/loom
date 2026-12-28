//! The guards agy is registered with, over agy's payload and answer.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::hooks::guard::agy::translate;
use crate::hooks::guard::context::Context;
use crate::hooks::guard::deadline::Watchdog;
use crate::hooks::guard::entry::{run_agy_guard, serve_agy, speaks_agy, Judged, AGY_GUARDS};
use crate::hooks::guard::registry::{Guard, OnBadPayload};
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};
use crate::user_config::redirect_user_config;

/// The stdout of a run, which must exit 0 and leave stderr empty.
fn run(name: &str, stdin: &str, env: &[(&str, &str)]) -> String {
    let empty = tempfile::tempdir().unwrap();
    let _config = redirect_user_config(empty.path().join("config.toml"));
    let vars: HashMap<String, String> = env
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let stdin = Cursor::new(stdin.as_bytes().to_vec());
    let lookup = move |key: &str| vars.get(key).cloned();
    let code = run_agy_guard(name, stdin, &lookup, &mut out, &mut err);
    assert_eq!((code, err.as_slice()), (0, &b""[..]), "{name}");
    String::from_utf8(out).unwrap()
}

fn payload(cwd: &Path, command: &str) -> Value {
    json!({
        "cwd": cwd,
        "workspacePaths": [cwd],
        "conversationId": "conv-1",
        "hookEventName": "PreToolUse",
        "toolCall": {"name": "run_command", "args": {"CommandLine": command}},
    })
}

/// The reason of the refusal `name` gives `command`, run from `cwd`.
#[track_caller]
fn refusal(name: &str, cwd: &Path, command: &str) -> String {
    let out = run(name, &payload(cwd, command).to_string(), &[]);
    let answer: Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("no JSON: {out:?}"));
    assert_eq!(answer.as_object().unwrap().len(), 2, "{out}");
    assert_eq!(answer["decision"], "deny");
    answer["reason"].as_str().unwrap().to_owned()
}

#[test]
fn the_advisory_only_guards_do_not_answer_agy() {
    for name in ["prefer-modern-tools", "no-preexisting-failures", "nothing"] {
        assert!(!speaks_agy(name), "{name}");
    }
    for name in AGY_GUARDS {
        assert!(
            crate::hooks::guard::registry::find(name).is_some(),
            "{name}"
        );
    }
    assert_eq!(AGY_GUARDS.len(), 5);
}

#[test]
fn an_agy_call_carries_no_loom_identity() {
    let calls = translate(&payload(Path::new("/p"), "ls")).unwrap();
    let call = &calls[0];
    assert_eq!(call["session_id"], "conv-1");
    for field in ["agent_type", "agent_id", "transcript_path"] {
        assert!(call.get(field).is_none(), "{field}: {call}");
    }
}

/// The tool, path and rest of the input of each call `name` becomes.
fn translated(name: &str, args: Value) -> Vec<(String, String, Value)> {
    let sent = json!({"cwd": "/p", "toolCall": {"name": name, "args": args}});
    let calls = translate(&sent).unwrap();
    let mut read = Vec::new();
    for call in calls {
        let mut input = call["tool_input"].clone();
        let path = input.as_object_mut().unwrap().remove("file_path").unwrap();
        let tool = call["tool_name"].as_str().unwrap().to_owned();
        read.push((tool, path.as_str().unwrap().to_owned(), input));
    }
    read
}

#[test]
fn a_tool_that_changes_a_file_is_handed_on_with_its_text() {
    let one =
        |tool: &str, path: &str, input: Value| vec![(tool.to_owned(), path.to_owned(), input)];
    let edit = json!({"old_string": "a", "new_string": "b", "replace_all": true});
    let change = json!({"TargetContent": "a", "ReplacementContent": "b", "AllowMultiple": true});
    let mut single = change.clone();
    single["TargetFile"] = json!("/f");
    assert_eq!(
        translated("replace_file_content", single),
        one("Edit", "/f", edit.clone())
    );
    let several = json!({"TargetFile": "/f", "ReplacementChunks": [change]});
    assert_eq!(
        translated("multi_replace_file_content", several),
        one("MultiEdit", "/f", json!({"edits": [edit]}))
    );
    let nothing = json!({"old_string": null, "new_string": null, "replace_all": null});
    for (name, args, tool, input) in [
        (
            "write_to_file",
            json!({"TargetFile": "/f", "CodeContent": "x"}),
            "Write",
            json!({"content": "x"}),
        ),
        (
            "write_to_file",
            json!({"TargetFile": "/f", "EmptyFile": true}),
            "Write",
            json!({"content": ""}),
        ),
        ("create_file", json!({"Path": "/f"}), "Write", json!({})),
        ("edit_file", json!({"Path": "file:///f"}), "Edit", nothing),
        (
            "delete_file",
            json!({"Path": "/f"}),
            "Write",
            json!({"content": ""}),
        ),
        ("read_file", json!({"Path": "/f"}), "Read", json!({})),
    ] {
        assert_eq!(translated(name, args), one(tool, "/f", input), "{name}");
    }
}

#[test]
fn a_search_is_handed_on_as_one_and_a_listing_is_not() {
    let search = |includes: Value| {
        let args = json!({"SearchPath": "/d", "Query": "KEY", "Includes": includes});
        let sent = json!({"cwd": "/p", "toolCall": {"name": "grep_search", "args": args}});
        let call = translate(&sent).unwrap().remove(0);
        assert_eq!(call["tool_name"], "Grep");
        call["tool_input"].clone()
    };
    let plain = json!({"path": "/d", "pattern": "KEY", "output_mode": "content"});
    assert_eq!(search(Value::Null), plain);
    assert_eq!(search(json!([])), plain);
    assert_eq!(search(json!(["*.rs", "*.md"]))["glob"], "*.rs *.md");
    for (name, key) in [
        ("list_dir", "DirectoryPath"),
        ("find_by_name", "SearchDirectory"),
    ] {
        let read = vec![("Read".to_owned(), "/d".to_owned(), json!({}))];
        assert_eq!(translated(name, json!({key: "/d"})), read, "{name}");
    }
}

#[test]
fn a_move_changes_both_of_its_paths_and_a_copy_only_one() {
    let pair = |source: (&str, Value)| {
        vec![
            (source.0.to_owned(), "/a".to_owned(), source.1),
            ("Write".to_owned(), "/b".to_owned(), json!({})),
        ]
    };
    let left = || pair(("Write", json!({"content": ""})));
    let paths = json!({"SourcePath": "/a", "DestinationPath": "/b"});
    assert_eq!(translated("move_file", paths.clone()), left());
    assert_eq!(
        translated("rename_file", json!({"OldPath": "/a", "NewPath": "/b"})),
        left()
    );
    assert_eq!(translated("copy_file", paths), pair(("Read", json!({}))));
}

#[test]
fn attribution_and_broad_staging_are_denied() {
    let project = tempfile::tempdir().unwrap();
    let attributed = "git commit -m 'x\n\nCo-Authored-By: Claude <noreply@anthropic.com>'";
    let reason = refusal("commit-filter", project.path(), attributed);
    assert!(reason.starts_with("[commit-filter/"), "{reason}");
    let reason = refusal("git-add-guard", project.path(), "git add -A");
    assert!(
        reason.starts_with("[git-add-guard/dangerous-add]"),
        "{reason}"
    );
}

/// A plain session: no loom variable, so neither main agent nor subagent.
#[test]
fn an_ordinary_command_is_silent_in_every_guard() {
    let project = tempfile::tempdir().unwrap();
    for name in AGY_GUARDS {
        for command in ["cargo build", "git commit -m 'fix: a typo'", "git add a.rs"] {
            let out = run(name, &payload(project.path(), command).to_string(), &[]);
            assert_eq!(out, "", "{name} {command}");
        }
    }
}

#[test]
fn a_verdict_that_only_advises_prints_nothing() {
    let project = tempfile::tempdir().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let env = [("TMPDIR", tmp.path().to_str().unwrap())];
    let call = payload(project.path(), "sleep 120").to_string();
    assert_eq!(run("poll-guard", &call, &env), "");
}

#[test]
fn worktree_isolation_judges_from_the_payload_directory() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path().canonicalize().unwrap();
    let worktree = root.join(".worktrees/stage");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();

    let reason = refusal("worktree-isolation", &worktree, "cat ../../secrets.txt");

    assert!(reason.starts_with("[worktree-isolation/"), "{reason}");
}

#[test]
fn an_unreadable_payload_is_denied_by_every_guard_that_blocks_it() {
    for name in ["commit-filter", "git-add-guard", "worktree-isolation"] {
        let out = run(name, "{", &[]);
        assert!(out.contains("\"decision\":\"deny\""), "{name}: {out:?}");
    }
}

/// Takes most of the deadline below and then refuses the second path.
fn slow_check(ctx: &Context) -> Result<Verdict, Unparsed> {
    thread::sleep(Duration::from_millis(400));
    if ctx.tool_input()["file_path"] == "/b" {
        return Ok(Verdict::Block(Block::new("slow", "refused")));
    }
    Ok(Verdict::Allow)
}

/// Each path alone is within the deadline; together they are past it.
#[test]
fn one_deadline_spans_every_call_of_an_invocation() {
    let guard = Guard {
        name: "sensitive-files",
        check: slow_check,
        on_bad_payload: OnBadPayload::Block,
        requires_env: &[],
    };
    let sent = json!({"toolCall": {"name": "read_file", "args": {"Path": "/a", "File": "/b"}}});
    let stdin = Cursor::new(sent.to_string().into_bytes());
    let (fired, expired) = mpsc::channel();
    let watchdog = Watchdog::arm(Duration::from_millis(600), move || {
        let _ = fired.send(());
    });
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let judged = Judged::default();
    serve_agy(
        &guard,
        stdin,
        &|_| None,
        &mut out,
        &mut err,
        watchdog,
        &judged,
    );

    assert!(expired.try_recv().is_ok(), "the deadline never passed");
    assert!(out.is_empty(), "an answer was written after the expiry");
}
