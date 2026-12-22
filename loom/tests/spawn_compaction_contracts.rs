//! Contracts: Codex-bound spawns get no worker brief, a slow brief still
//! reaches the brief handoff, and compaction resets only the session's prompt record.

#[path = "integration/helpers.rs"]
// only loom_bin_path() and clear_relay_env() are used
#[allow(dead_code)]
mod helpers;

use chrono::Utc;
use loom::context::delivery::{
    hook_recipient_id, load_deliveries, record_delivery, DeliveredNode, DeliveryRecord,
};
use loom::context::local_overlay::local_overlay_key;
use loom::fs::permissions::constants::{
    HOOK_BOUNDED, HOOK_COMMON, HOOK_KNOWLEDGE_ORIENT, HOOK_READ_DISCIPLINE, HOOK_READ_LEDGER,
    HOOK_SPAWN_GUARD,
};
use loom::process::sandbox_probe::skip_without_process_tree;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

const NONCE: &str = "0123456789abcdef0123456789abcdef";
const BRIEF: &str = "<!-- loom-worker-brief nonce=0123456789abcdef0123456789abcdef -->\n## Scoped worker brief\n\nScoped fact only.";

const STUB: &str = r#"#!/usr/bin/env bash
cat >/dev/null
printf '%s\n' "$*" >>"$LOOM_CALLS"
[[ "$1" == "hook" && "$2" == "worker-brief" ]] || exit 0
[[ -z "${WORKER_BRIEF_SLEEP:-}" ]] || sleep "$WORKER_BRIEF_SLEEP"
printf '%s\n' "$WORKER_BRIEF_RESPONSE"
"#;

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn install(dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let path = dir.join(name);
        fs::write(&path, content).unwrap_or_else(|e| panic!("write {name}: {e}"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

fn install_spawn_guard() -> (TempDir, PathBuf) {
    let temp = TempDir::new().expect("create hook dir");
    fs::create_dir_all(temp.path().join("bin")).expect("create stub bin");
    install(
        temp.path(),
        &[
            ("_bounded.sh", HOOK_BOUNDED),
            ("_common.sh", HOOK_COMMON),
            ("_parser.sh", loom::fs::permissions::constants::HOOK_PARSER),
            (
                "_parser_expand.sh",
                loom::fs::permissions::constants::HOOK_PARSER_EXPAND,
            ),
            (
                "_parser_scan.sh",
                loom::fs::permissions::constants::HOOK_PARSER_SCAN,
            ),
            (
                "_identity.sh",
                loom::fs::permissions::constants::HOOK_IDENTITY,
            ),
            (
                "_stage_lookup.sh",
                loom::fs::permissions::constants::HOOK_STAGE_LOOKUP,
            ),
            (
                "_containment.sh",
                loom::fs::permissions::constants::HOOK_CONTAINMENT,
            ),
            (
                "_heartbeat.sh",
                loom::fs::permissions::constants::HOOK_HEARTBEAT,
            ),
            (
                "_spawn_policy.sh",
                loom::fs::permissions::constants::HOOK_SPAWN_POLICY,
            ),
            (
                "_unit_claims.sh",
                loom::fs::permissions::constants::HOOK_UNIT_CLAIMS,
            ),
            ("_read_discipline.sh", HOOK_READ_DISCIPLINE),
            ("_read_ledger.sh", HOOK_READ_LEDGER),
            ("spawn-guard.sh", HOOK_SPAWN_GUARD),
            ("bin/loom", STUB),
        ],
    );
    let hook = temp.path().join("spawn-guard.sh");
    (temp, hook)
}

fn run_bash(mut cmd: Command, hook: &Path, payload: &str) -> Out {
    cmd.arg(hook)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("spawn hook");
    child
        .stdin
        .take()
        .expect("hook stdin")
        .write_all(payload.as_bytes())
        .expect("write payload");
    let output = child.wait_with_output().expect("wait for hook");
    Out {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// One Task spawn through spawn-guard.sh with the PATH stub; returns the hook
/// output, the stub's recorded argv lines and the brief handed over, if any.
fn spawn(hook: &Path, tool_input: Value, sleep: Option<&str>) -> (Out, String, Option<String>) {
    let scratch = TempDir::new().expect("create scratch dir");
    let stub_bin = hook.parent().expect("hook dir").join("bin");
    let calls = scratch.path().join("calls");
    let mut cmd = Command::new("bash");
    helpers::clear_relay_env(&mut cmd)
        .current_dir(scratch.path())
        .env_remove("LOOM_HOOK_DEBUG")
        .env("HOME", scratch.path())
        .env("TMPDIR", scratch.path())
        .env("PATH", format!("{}:/usr/bin:/bin", stub_bin.display()))
        .env("LOOM_STAGE_ID", "test-stage")
        .env("LOOM_MAIN_AGENT_PID", std::process::id().to_string())
        .env("LOOM_WORK_DIR", scratch.path())
        .env("LOOM_SESSION_ID", "test-session")
        .env("LOOM_SESSION_TYPE", "stage")
        .env("LOOM_CALLS", &calls)
        .env(
            "WORKER_BRIEF_RESPONSE",
            json!({"nonce": NONCE, "brief": BRIEF}).to_string(),
        );
    if let Some(seconds) = sleep {
        cmd.env("WORKER_BRIEF_SLEEP", seconds);
    }
    let payload = json!({"tool_name": "Task", "session_id": "parent", "prompt_id": "turn-1",
                         "tool_input": tool_input})
    .to_string();
    let out = run_bash(cmd, hook, &payload);
    assert!(
        !out.stdout.contains("updatedInput"),
        "spawn-guard rewrote the call: {}",
        out.stdout
    );
    let recorded = fs::read_to_string(&calls).unwrap_or_default();
    (out, recorded, handed_brief(scratch.path()))
}

/// The one brief spawn-guard.sh left in the handoff for SubagentStart, if any.
fn handed_brief(work: &Path) -> Option<String> {
    let dir = work.join("subagents/test-stage/brief-handoff");
    let mut briefs: Vec<String> = fs::read_dir(dir)
        .ok()?
        .map(|entry| entry.expect("handoff entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| {
            let entry: Value =
                serde_json::from_str(&fs::read_to_string(path).expect("read")).expect("entry JSON");
            entry["brief"].as_str().expect("brief string").to_string()
        })
        .collect();
    assert!(briefs.len() <= 1, "more than one entry: {briefs:?}");
    briefs.pop()
}

#[test]
fn codex_plugin_spawns_receive_no_worker_brief() {
    if skip_without_process_tree("codex_plugin_spawns_receive_no_worker_brief") {
        return;
    }
    let (_hooks, hook) = install_spawn_guard();
    let plugin = json!({"subagent_type": "codex:codex-rescue", "model": "sonnet",
                        "prompt": "rescue this unit"});
    let (out, calls, handed) = spawn(&hook, plugin, None);
    assert_eq!(out.code, 2, "stderr={}", out.stderr);
    assert!(
        !calls.contains("hook worker-brief"),
        "spawn guard asked for a worker brief; calls={calls}"
    );
    assert_eq!(handed, None, "a Codex plugin spawn was handed a brief");
    let engineer = json!({"subagent_type": "loom-software-engineer", "model": "sonnet",
                          "prompt": "engineer task"});
    let (out, calls, handed) = spawn(&hook, engineer, None);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert_eq!(
        handed.as_deref(),
        Some(BRIEF),
        "engineer spawn lost its worker brief; calls={calls}"
    );
}

#[test]
fn slow_worker_brief_still_reaches_the_handoff() {
    if skip_without_process_tree("slow_worker_brief_still_reaches_the_handoff") {
        return;
    }
    let (_hooks, hook) = install_spawn_guard();
    let input = json!({"subagent_type": "loom-software-engineer", "model": "sonnet",
                       "prompt": "slow brief task"});

    let (out, calls, handed) = spawn(&hook, input, Some("3.5"));

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert_eq!(
        handed.as_deref(),
        Some(BRIEF),
        "a 3.5 s worker brief did not reach the handoff; calls={calls}"
    );
}

fn prompt_record(recipient_id: &str) -> DeliveryRecord {
    DeliveryRecord {
        recipient_id: recipient_id.to_string(),
        launch_id: format!("launch-{recipient_id}"),
        context_epoch: "epoch-1".to_string(),
        delivered: vec![DeliveredNode {
            node_id: "node-1".to_string(),
            content_hash: "hash-1".to_string(),
        }],
        written_at: Utc::now(),
    }
}

/// Runs knowledge-orient.sh outside any stage with a compact payload for
/// `session-a` in the checkout at `root`.
fn compact_session_a(root: &Path) -> Out {
    let hooks = TempDir::new().expect("create hook dir");
    install(
        hooks.path(),
        &[
            ("_bounded.sh", HOOK_BOUNDED),
            ("knowledge-orient.sh", HOOK_KNOWLEDGE_ORIENT),
        ],
    );
    let loom_home = TempDir::new().expect("create LOOM_HOME");
    fs::write(
        loom_home.path().join("config.toml"),
        "[update]\ncheck = false\n",
    )
    .expect("write scratch user config");
    let mut cmd = Command::new("bash");
    helpers::clear_relay_env(&mut cmd)
        .current_dir(root)
        .env_remove("LOOM_STAGE_ID")
        .env("LOOM_WORK_DIR", root)
        .env("LOOM_BIN", helpers::loom_bin_path())
        .env("LOOM_HOME", loom_home.path());
    let payload = json!({"source": "compact", "session_id": "session-a", "cwd": root}).to_string();
    run_bash(cmd, &hooks.path().join("knowledge-orient.sh"), &payload)
}

#[test]
fn compacted_ordinary_session_loses_only_its_prompt_record() {
    let root = TempDir::new().expect("create checkout");
    let work = root.path().join(".loom").join("work");
    fs::create_dir_all(&work).expect("create work dir");
    let (plan, stage) = local_overlay_key(root.path());
    let session_a = hook_recipient_id(&stage, Some("session-a"));
    let session_b = hook_recipient_id(&stage, Some("session-b"));
    for recipient in [&session_a, &session_b] {
        record_delivery(&work, &plan, &stage, &prompt_record(recipient)).expect("file record");
    }

    let out = compact_session_a(root.path());

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(out.stdout.is_empty(), "stdout={}", out.stdout);
    let left: Vec<String> = load_deliveries(&work, &plan, &stage)
        .expect("load deliveries")
        .into_iter()
        .map(|record| record.recipient_id)
        .collect();
    assert!(
        !left.contains(&session_a),
        "session-a kept its record: {left:?}"
    );
    assert!(
        left.contains(&session_b),
        "session-b lost its record: {left:?}"
    );
}
