//! Contract: outside a loom stage the installed spawn guard refuses an untyped
//! spawn that names no model, telling the caller to pass `model` or an agent type,
//! and never rewrites the call; an explicit model only draws a warning.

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
        ("_lifecycle.sh", hooks::HOOK_LIFECYCLE),
        ("_unit_queue.sh", hooks::HOOK_UNIT_QUEUE),
        ("_read_discipline.sh", hooks::HOOK_READ_DISCIPLINE),
        ("_read_ledger.sh", hooks::HOOK_READ_LEDGER),
        ("spawn-guard.sh", hooks::HOOK_SPAWN_GUARD),
    ] {
        let path = dir.join(name);
        fs::write(&path, content).unwrap_or_else(|e| panic!("write {name}: {e}"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    dir.join("spawn-guard.sh")
}

/// Runs the guard on a `Task` spawn with no loom stage in the environment, so the
/// enforcement gate does not pass, and returns its exit code, stdout and stderr.
fn run_ungated(tool_input: Value) -> (Option<i32>, String, String) {
    let (hooks_dir, home, cwd) = (temp(), temp(), temp());
    let guard = install_guard(hooks_dir.path());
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
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn temp() -> TempDir {
    TempDir::new().expect("create temp dir")
}

#[test]
fn untyped_spawn_outside_stage_without_a_model_is_refused_and_never_rewritten() {
    let (code, stdout, stderr) =
        run_ungated(json!({"subagent_type": "general-purpose", "prompt": "x"}));
    assert_eq!(code, Some(2), "stdout={stdout} stderr={stderr}");
    assert!(stdout.trim().is_empty(), "stdout={stdout}");
    assert!(
        stderr.contains("pass `model` (sonnet is the usual choice)"),
        "the refusal must name the way out: stderr={stderr}"
    );
}

#[test]
fn untyped_spawn_outside_stage_with_a_model_is_kept_and_warned() {
    let (code, stdout, stderr) = run_ungated(json!({
        "subagent_type": "general-purpose",
        "prompt": "x",
        "model": "haiku"
    }));
    assert_eq!(code, Some(0), "stderr={stderr}");
    let out: Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|e| panic!("{stdout}: {e}"));
    assert!(
        out["hookSpecificOutput"].get("updatedInput").is_none(),
        "an explicit model must not be rewritten: output={out}"
    );
}
