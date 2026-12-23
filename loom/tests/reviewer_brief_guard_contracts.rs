//! Contract: the installed hooks deliver a `loom-code-reviewer` its brief as
//! SubagentStart context, never through a rewritten Agent call. spawn-guard.sh
//! computes no worker brief for a reviewer and prints no `updatedInput`;
//! subagent-start.sh then prints the preamble and the reviewer brief of
//! `loom hook reviewer-brief`, blank-line separated, and nothing when Claude Code
//! starts the same agent again (a resumed agent).

#[path = "integration/helpers.rs"]
// only clear_relay_env() and run_hook_process() are used
#[allow(dead_code)]
mod helpers;

use helpers::{clear_relay_env, run_hook_process, test_support::write_executable};
use loom::fs::permissions::constants as hooks;
use loom::process::sandbox_probe::skip_without_process_tree;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;

const WORKER_NONCE: &str = "0123456789abcdef0123456789abcdef";
const REVIEWER_NONCE: &str = "fedcba9876543210fedcba9876543210";

const STUB: &str = r#"#!/usr/bin/env bash
printf '%s\n' "$*" >>"$LOOM_CALLS"
case "$1 $2" in
"hook worker-brief")
	cat >/dev/null
	printf '%s\n' "$WORKER_BRIEF_RESPONSE"
	;;
"hook reviewer-brief") printf '%s\n' "$REVIEWER_BRIEF_RESPONSE" ;;
"hook reviewer-model") printf 'model=opus effort=high\n' ;;
esac
exit 0
"#;

/// Installs both hooks beside every file they source or read, as the installer
/// does, with the stub loom under `bin/`.
fn install_hooks(dir: &Path) {
    for (name, content) in [
        ("_bounded.sh", hooks::HOOK_BOUNDED),
        ("_common.sh", hooks::HOOK_COMMON),
        ("_parser.sh", hooks::HOOK_PARSER),
        ("_parser_expand.sh", hooks::HOOK_PARSER_EXPAND),
        ("_parser_scan.sh", hooks::HOOK_PARSER_SCAN),
        ("_identity.sh", hooks::HOOK_IDENTITY),
        ("_stage_lookup.sh", hooks::HOOK_STAGE_LOOKUP),
        ("_containment.sh", hooks::HOOK_CONTAINMENT),
        ("_heartbeat.sh", hooks::HOOK_HEARTBEAT),
        ("_spawn_policy.sh", hooks::HOOK_SPAWN_POLICY),
        ("_lifecycle.sh", hooks::HOOK_LIFECYCLE),
        ("_unit_queue.sh", hooks::HOOK_UNIT_QUEUE),
        ("_read_discipline.sh", hooks::HOOK_READ_DISCIPLINE),
        ("_read_ledger.sh", hooks::HOOK_READ_LEDGER),
        ("_subagent-preamble.txt", hooks::HOOK_SUBAGENT_PREAMBLE),
        ("spawn-guard.sh", hooks::HOOK_SPAWN_GUARD),
        ("subagent-start.sh", hooks::HOOK_SUBAGENT_START),
        ("bin/loom", STUB),
    ] {
        fs::create_dir_all(dir.join(name).parent().expect("parent")).expect("create dir");
        write_executable(&dir.join(name), content);
    }
}

fn worker_brief() -> String {
    format!("<!-- loom-worker-brief nonce={WORKER_NONCE} -->\n## Scoped worker brief\n\nScoped fact only.")
}

fn reviewer_brief() -> String {
    format!(
        "<!-- loom-reviewer-brief nonce={REVIEWER_NONCE} -->\n## Test-integrity events\n\n### TI-edit-src/calc_tests.rs (accepted)\n\n```text\nassert_eq!(x, 5);\n```"
    )
}

/// One stage session: the gate environment, a stub loom answering both brief
/// hooks, and a shared work directory.
struct Session {
    hooks: TempDir,
    home: TempDir,
    cwd: TempDir,
    work: TempDir,
}

impl Session {
    fn new() -> Self {
        let session = Self {
            hooks: temp(),
            home: temp(),
            cwd: temp(),
            work: temp(),
        };
        install_hooks(session.hooks.path());
        session
    }

    /// Runs the installed `hook` on `payload` as a live stage session would.
    fn run(&self, hook: &str, payload: &Value) -> Output {
        let bin = self.hooks.path().join("bin");
        let worker = json!({"nonce": WORKER_NONCE, "brief": worker_brief()}).to_string();
        let reviewer = json!({"nonce": REVIEWER_NONCE, "brief": reviewer_brief()}).to_string();
        let mut cmd = Command::new("bash");
        clear_relay_env(&mut cmd)
            .arg(self.hooks.path().join(hook))
            .current_dir(self.cwd.path())
            .env_remove("LOOM_HOOK_DEBUG")
            .env_remove("COMMIT_FILTER_DEBUG")
            .env("LOOM_SESSION_TYPE", "stage")
            .env("HOME", self.home.path())
            .env("TMPDIR", self.home.path())
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("LOOM_BIN", bin.join("loom"))
            .env("LOOM_STAGE_ID", "test-stage")
            .env("LOOM_MAIN_AGENT_PID", std::process::id().to_string())
            .env("LOOM_WORK_DIR", self.work.path())
            .env("LOOM_SESSION_ID", "test-session")
            .env("LOOM_CALLS", bin.join("calls"))
            .env("WORKER_BRIEF_RESPONSE", worker)
            .env("REVIEWER_BRIEF_RESPONSE", reviewer);
        run_hook_process(&mut cmd, payload.to_string().as_bytes())
    }
}

fn stdout_of(out: &Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr={stderr}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn reviewer_briefs_arrive_as_start_context_once() {
    if skip_without_process_tree("reviewer_briefs_arrive_as_start_context_once") {
        return;
    }
    let session = Session::new();
    // The stub's configured pair; any other pair is refused before a brief is computed.
    let spawn = json!({"tool_name": "Agent", "session_id": "parent", "prompt_id": "turn-1",
        "transcript_path": "/x/parent.jsonl", "cwd": "/x",
        "tool_input": {"subagent_type": "loom-code-reviewer", "description": "review",
            "prompt": "Review the stage diff.", "model": "opus", "effort": "high"}});
    let start = json!({"hook_event_name": "SubagentStart", "agent_id": "a1",
        "agent_type": "loom-code-reviewer", "session_id": "parent", "prompt_id": "turn-1"});

    let guard = stdout_of(&session.run("spawn-guard.sh", &spawn));
    assert!(
        !guard.contains("updatedInput") && !guard.contains("permissionDecision"),
        "the guard rewrote the call: {guard}"
    );
    let first = stdout_of(&session.run("subagent-start.sh", &start));
    let again = stdout_of(&session.run("subagent-start.sh", &start));

    let value: Value = serde_json::from_str(first.trim())
        .unwrap_or_else(|e| panic!("start output is not JSON ({e}): {first}"));
    let preamble = hooks::HOOK_SUBAGENT_PREAMBLE.trim_end_matches('\n');
    let expected = format!("{preamble}\n\n{}", reviewer_brief());
    let calls = fs::read_to_string(session.hooks.path().join("bin/calls")).unwrap_or_default();
    assert_eq!(
        value["hookSpecificOutput"]["additionalContext"].as_str(),
        Some(expected.as_str()),
        "calls={calls}"
    );
    assert!(
        !calls.contains("hook worker-brief"),
        "a reviewer spawn computed a worker brief: {calls}"
    );
    assert!(
        again.is_empty(),
        "a resumed reviewer got its context again: {again}"
    );
}

fn temp() -> TempDir {
    TempDir::new().expect("create temp dir")
}
