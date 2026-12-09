//! Contract: outside a loom stage the installed spawn guard hands every typed
//! spawn, `Explore` included, a prompt that names the lookups a subagent uses to
//! find code (`loom map --find-all <symbol>`, `loom knowledge context --query`).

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

/// Installs spawn-guard.sh beside every file it sources or reads, as the
/// installer does, and returns the guard's path.
fn install_guard(dir: &Path) -> PathBuf {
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
        ("spawn-guard.sh", hooks::HOOK_SPAWN_GUARD),
    ] {
        let path = dir.join(name);
        fs::write(&path, content).unwrap_or_else(|e| panic!("write {name}: {e}"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    dir.join("spawn-guard.sh")
}

fn temp() -> TempDir {
    TempDir::new().expect("create temp dir")
}

/// Runs the guard on a `Task` spawn of `subagent_type` with no loom stage in
/// the environment and returns the rewritten prompt.
fn rewritten_prompt(subagent_type: &str) -> String {
    let (hooks_dir, home, cwd) = (temp(), temp(), temp());
    let guard = install_guard(hooks_dir.path());
    let tool_input = json!({
        "subagent_type": subagent_type,
        "description": "find the parser",
        "prompt": "Find where the config parser is defined."
    });
    let payload = json!({"tool_name": "Task", "tool_input": tool_input}).to_string();
    let mut cmd = Command::new("bash");
    clear_relay_env(&mut cmd)
        .arg(&guard)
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
    out["hookSpecificOutput"]["updatedInput"]["prompt"]
        .as_str()
        .unwrap_or_else(|| panic!("{subagent_type}: no rewritten prompt: output={out}"))
        .to_string()
}

fn assert_names_lookups(subagent_type: &str) {
    let prompt = rewritten_prompt(subagent_type);
    for lookup in LOOKUPS {
        assert!(
            prompt.contains(lookup),
            "{subagent_type} spawn prompt does not name `{lookup}`:\n{prompt}"
        );
    }
}

#[test]
fn typed_spawn_prompt_names_lookups() {
    assert_names_lookups("loom-software-engineer");
}

#[test]
fn explore_spawn_prompt_names_lookups() {
    assert_names_lookups("Explore");
}
