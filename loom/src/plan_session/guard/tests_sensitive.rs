//! Sensitive-file tests of the planning PreToolUse guard: the rule of the installed
//! `sensitive-files` hook, which a planning session does not load.

use std::fs;

use anyhow::Result;
use serde_json::{json, Value};

use super::tests::{assert_deny, payload, Fixture};
use crate::plan_session::kind::SessionKind;
use crate::user_config::{redirect_user_config, UserConfigRedirect};

/// A session over a project holding fake sensitive files, away from the host's config.
fn fixture() -> Result<(Fixture, UserConfigRedirect)> {
    let f = Fixture::new(SessionKind::Authoring)?;
    let config = redirect_user_config(f.home.join("config.toml"));
    for name in [".env", ".env.example", "doc/notes/.env"] {
        fs::write(f.root.join(name), "KEY=fake\n")?;
    }
    Ok((f, config))
}

fn reason(f: &Fixture, call: &Value) -> String {
    let answer = assert_deny(f.run(call.to_string().as_bytes()));
    answer["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_file_tool_on_a_sensitive_file_is_denied() -> Result<()> {
    let (f, _config) = fixture()?;
    for tool in ["Edit", "Write", "MultiEdit"] {
        let why = reason(&f, &payload(tool, &f.root.join("doc/notes/.env")));
        assert!(why.contains("Sensitive files are closed"), "{tool}: {why}");
    }
    let why = reason(&f, &payload("Read", &f.root.join(".env")));
    assert!(why.contains("Sensitive files are closed"), "{why}");
    f.check(payload("Read", &f.root.join(".env.example")), false);
    f.write(&f.root.join("doc/notes/new.env"), false);
    Ok(())
}

#[test]
fn a_grep_for_a_sensitive_file_is_denied() -> Result<()> {
    let (f, _config) = fixture()?;
    let grep = |path: &str, glob: Value| json!({"tool_name": "Grep", "tool_input": {"pattern": "KEY", "path": path, "glob": glob}});
    f.check(grep(".env", Value::Null), true);
    f.check(grep("doc/notes", json!(".env*")), true);
    f.check(grep("doc/notes", Value::Null), false);
    Ok(())
}

#[test]
fn ordinary_commands_of_a_planning_session_stay_undecided() -> Result<()> {
    let (f, _config) = fixture()?;
    for command in [
        "git status",
        "git status --short && git log --oneline -5",
        "git diff --stat",
        "ls",
        "ls -la doc/plans",
        "loom knowledge context --query 'how are .env files handled' --budget-tokens 1500",
        "loom knowledge show architecture",
        "loom plan summary list",
        "loom plan summary seal doc/plans/PLAN-a.md",
        "loom map --find-all main",
    ] {
        let call = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": command}, "cwd": f.root});
        f.check(call, false);
    }
    Ok(())
}

/// The guard reads what the Claude Code `Grep` tool would: the lines of the
/// files git does not ignore.
#[test]
fn a_grep_that_would_print_an_env_file_is_denied() -> Result<()> {
    let (f, _config) = fixture()?;
    let grep = |mode: &str| json!({"tool_name": "Grep", "tool_input": {"pattern": "KEY", "path": "doc/notes", "output_mode": mode}, "cwd": f.root});
    let why = reason(&f, &grep("content"));
    assert!(why.contains("!.env*"), "{why}");
    f.check(grep("files_with_matches"), false);
    Ok(())
}

/// Every call sent to the guard is denied then, so the reason names the file at fault.
#[test]
fn a_broken_policy_denies_a_command_and_names_the_file() -> Result<()> {
    let (f, _config) = fixture()?;
    fs::write(f.session.guard(), "{")?;
    let why = reason(
        &f,
        &json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
    );
    assert!(why.contains("cannot load the guard policy"), "{why}");
    let guard = f.session.guard();
    assert!(why.contains(&guard.display().to_string()), "{why}");
    Ok(())
}

/// The guard judges a Bash call whenever the hook matcher sends it one.
#[test]
fn a_command_that_opens_a_sensitive_file_is_denied() -> Result<()> {
    let (f, _config) = fixture()?;
    let bash = |command: &str| json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": f.root});
    for command in ["cat .env", "cd doc/notes && cat .env", "cat .env \"oops"] {
        f.check(bash(command), true);
    }
    for command in ["ls -la .env", "loom map --outline README.md", "echo \"oops"] {
        f.check(bash(command), false);
    }
    f.check(json!({"tool_name": "Bash", "tool_input": "cat .env"}), true);
    Ok(())
}
