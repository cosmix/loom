//! Contract: in a plain session (no loom stage) the installed SubagentStart hook
//! hands every typed subagent, `Explore` included, context that names the lookups
//! a subagent uses to find code (`loom map --find-all <symbol>`,
//! `loom knowledge context --query`).

#[path = "integration/helpers.rs"]
// only clear_relay_env() and run_hook_process() are used
#[allow(dead_code)]
mod helpers;

use helpers::{clear_relay_env, run_hook_process};
use loom::fs::permissions::constants as hooks;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const LOOKUPS: [&str; 2] = [
    "loom map --find-all <symbol>",
    "loom knowledge context --query",
];

/// Installs subagent-start.sh beside every file it sources or reads, as the
/// installer does, and returns the hook's path.
fn install_hook(dir: &Path) -> PathBuf {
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
        ("_read_discipline.sh", hooks::HOOK_READ_DISCIPLINE),
        ("_read_ledger.sh", hooks::HOOK_READ_LEDGER),
        ("_subagent-preamble.txt", hooks::HOOK_SUBAGENT_PREAMBLE),
        ("subagent-start.sh", hooks::HOOK_SUBAGENT_START),
    ] {
        let path = dir.join(name);
        fs::write(&path, content).unwrap_or_else(|e| panic!("write {name}: {e}"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    dir.join("subagent-start.sh")
}

fn temp() -> TempDir {
    TempDir::new().expect("create temp dir")
}

/// Runs the hook for a SubagentStart of `subagent_type` with no loom stage in
/// the environment and returns the context it adds to the subagent.
fn start_context(subagent_type: &str) -> String {
    let (hooks_dir, home, cwd) = (temp(), temp(), temp());
    let hook = install_hook(hooks_dir.path());
    let payload = json!({
        "hook_event_name": "SubagentStart",
        "agent_id": "agent-1",
        "agent_type": subagent_type,
        "session_id": "parent-session"
    })
    .to_string();
    let mut cmd = Command::new("bash");
    clear_relay_env(&mut cmd)
        .arg(&hook)
        .current_dir(cwd.path())
        .env_remove("LOOM_HOOK_DEBUG")
        .env_remove("COMMIT_FILTER_DEBUG")
        .env("HOME", home.path())
        .env("TMPDIR", home.path())
        .env("PATH", "/usr/bin:/bin");
    let output = run_hook_process(&mut cmd, payload.as_bytes());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out: Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("parse {stdout:?}: {e}"));
    assert_eq!(out["hookSpecificOutput"]["hookEventName"], "SubagentStart");
    out["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_else(|| panic!("{subagent_type}: no additionalContext: output={out}"))
        .to_string()
}

fn assert_names_lookups(subagent_type: &str) {
    let prompt = start_context(subagent_type);
    for lookup in LOOKUPS {
        assert!(
            prompt.contains(lookup),
            "{subagent_type} SubagentStart context does not name `{lookup}`:\n{prompt}"
        );
    }
}

#[test]
fn typed_subagent_context_names_lookups() {
    assert_names_lookups("loom-software-engineer");
}

#[test]
fn explore_subagent_context_names_lookups() {
    assert_names_lookups("Explore");
}
