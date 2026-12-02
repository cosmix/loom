use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::hooks::guard::context::{AgentVerdict, Ancestry, Context};

fn executable(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\n").expect("write program");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn ctx(env: &[(&str, &str)]) -> Context<'static> {
    Context::for_test(env, json!({"tool_name": "Bash"}))
}

#[test]
fn the_hook_path_names_the_program_command_for_runs() {
    let hook_dir = tempfile::tempdir().expect("temp dir");
    let session_dir = tempfile::tempdir().expect("temp dir");
    let ps = executable(hook_dir.path(), "ps");
    executable(session_dir.path(), "planted");
    let hook_path = hook_dir.path().to_str().expect("utf-8").to_string();
    let path = session_dir.path().to_str().expect("utf-8").to_string();
    let ctx = ctx(&[("LOOM_HOOK_PATH", &hook_path), ("PATH", &path)]);
    assert_eq!(ctx.hook_path(), hook_path);
    let command = ctx.command_for("ps").expect("ps on the hook path");
    assert_eq!(command.get_program(), ps.as_os_str());
    let env_path = command
        .get_envs()
        .find(|(key, _)| *key == OsStr::new("PATH"));
    assert_eq!(
        env_path,
        Some((OsStr::new("PATH"), Some(OsStr::new(hook_path.as_str()))))
    );
    assert_eq!(
        ctx.find_program("planted"),
        None,
        "PATH is ignored while LOOM_HOOK_PATH is set"
    );
}

#[test]
fn path_is_the_fallback_and_relative_entries_never_resolve() {
    let dir = tempfile::tempdir().expect("temp dir");
    let tool = executable(dir.path(), "tool");
    let path = dir.path().to_str().expect("utf-8").to_string();
    assert_eq!(
        ctx(&[("PATH", &path), ("LOOM_HOOK_PATH", "")]).find_program("tool"),
        Some(tool.clone())
    );
    assert_eq!(ctx(&[("PATH", ".")]).find_program("tool"), None);
    assert_eq!(ctx(&[]).find_program("tool"), None);
    let absolute = tool.to_str().expect("utf-8");
    assert_eq!(ctx(&[]).find_program(absolute), Some(tool.clone()));
    assert_eq!(ctx(&[]).find_program("./tool"), None);
}

#[test]
fn var_treats_empty_as_unset() {
    let ctx = ctx(&[("A", ""), ("B", "b")]);
    assert_eq!(
        (ctx.var("A"), ctx.var("B"), ctx.var("C")),
        (None, Some("b".into()), None)
    );
}

#[test]
fn payload_accessors_read_their_fields() {
    let ctx = Context::for_test(
        &[],
        json!({
            "tool_name": "Bash",
            "cwd": "/repo/./x",
            "session_id": "s",
            "tool_use_id": "t",
            "tool_input": {"command": "ls", "run_in_background": true},
        }),
    )
    .with_process_dir("/repo");
    assert_eq!(ctx.tool_name(), "Bash");
    assert_eq!(ctx.command(), Some("ls"));
    assert_eq!(ctx.cwd(), Some("/repo/./x"));
    assert_eq!(ctx.process_dir(), Some(Path::new("/repo")));
    assert_eq!(
        (ctx.session_id(), ctx.tool_use_id()),
        (Some("s"), Some("t"))
    );
    assert!(ctx.run_in_background());
    assert_eq!(ctx.parse().map(|p| p.commands.len()), Ok(1));
}

#[test]
fn the_payload_decides_main_or_subagent_when_it_can() {
    let verdict = |payload: serde_json::Value| Context::for_test(&[], payload).agent_verdict();
    assert_eq!(verdict(json!({"agent_type": "x"})), AgentVerdict::Subagent);
    assert_eq!(
        verdict(json!({"transcript_path": "/p/s/subagents/agent-1.jsonl", "session_id": "s"})),
        AgentVerdict::Subagent
    );
    assert_eq!(
        verdict(json!({"transcript_path": "/p/abc.jsonl", "session_id": "abc"})),
        AgentVerdict::Main
    );
    assert_eq!(
        verdict(json!({"transcript_path": "/p/subagents/abc.jsonl", "session_id": "abc"})),
        AgentVerdict::Unknown
    );
    assert_eq!(
        verdict(json!({"transcript_path": "/p/other.jsonl", "session_id": "abc"})),
        AgentVerdict::Unknown
    );
    assert_eq!(verdict(json!({})), AgentVerdict::Unknown);
}

#[test]
fn test_overrides_fix_identity_answers() {
    let live = ctx(&[]).with_live_session(true);
    assert_eq!(
        (live.in_live_session(), live.main_agent_ancestry()),
        (true, Ancestry::Yes)
    );
    let dead = ctx(&[]).with_live_session(false);
    assert_eq!(
        (dead.in_live_session(), dead.main_agent_ancestry()),
        (false, Ancestry::No)
    );
    let unknown = ctx(&[])
        .with_ancestry(Ancestry::Unknown)
        .with_live_session(true);
    assert_eq!(unknown.main_agent_ancestry(), Ancestry::Unknown);
    assert!(ctx(&[]).with_subagent(true).is_subagent());
}

#[test]
fn without_a_main_agent_pid_there_is_no_live_session() {
    let ctx = Context::for_test(&[], json!({"tool_name": "Bash", "agent_type": "x"}));
    assert_eq!(ctx.main_agent_ancestry(), Ancestry::No);
    assert!(!ctx.in_live_session());
    assert!(
        !ctx.is_subagent(),
        "a subagent outside a loom session is not one"
    );
}

#[test]
fn the_command_drops_nul_bytes_for_every_reader() {
    let payload =
        json!({"tool_name": "Bash", "tool_input": {"command": "lo\u{0}om stage block x | grep y"}});
    let ctx = Context::for_test(&[], payload);
    assert_eq!(ctx.command(), Some("loom stage block x | grep y"));
    assert_eq!(ctx.raw_command(), Some("lo\u{0}om stage block x | grep y"));
    let only_nul = json!({"tool_name": "Bash", "tool_input": {"command": "\u{0}"}});
    assert_eq!(Context::for_test(&[], only_nul).command(), None);
}
