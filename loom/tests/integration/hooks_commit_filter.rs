//! Integration tests for hook commit message filtering
//!
//! Tests verify that the commit-filter guard correctly blocks commits
//! containing Claude co-authorship attribution per CLAUDE.md rule 8.
//!
//! These tests run `loom hook run commit-filter` over a payload on stdin.

use std::process::Command;
use tempfile::TempDir;

/// A temp directory holding a shim that runs the commit-filter guard, and its path.
fn setup_hook() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new().expect("create temp dir");
    let hook_path = super::helpers::write_guard_shim(temp.path(), "commit-filter");
    (temp, hook_path)
}

/// Run hook with tool_name and command, return exit code
/// The hook reads JSON from stdin: {"tool_name": "...", "tool_input": {"command": "..."}}
fn run_hook(hook_path: &std::path::Path, tool_name: &str, command: &str) -> i32 {
    run_hook_with_env(hook_path, tool_name, command, &[])
}

/// As `run_hook`, with the stage-session variables removed first (an acceptance
/// run may itself be a stage session) and then `env` applied on top.
fn run_hook_with_env(
    hook_path: &std::path::Path,
    tool_name: &str,
    command: &str,
    env: &[(&str, &str)],
) -> i32 {
    // Build JSON input matching what Claude Code sends
    let json_input = format!(
        r#"{{"tool_name": "{tool_name}", "tool_input": {{"command": {}}}}}"#,
        serde_json::to_string(command).unwrap_or_else(|_| format!("\"{command}\""))
    );

    let mut cmd = Command::new("bash");
    super::helpers::clear_relay_env(&mut cmd);
    cmd.arg(hook_path).envs(env.iter().copied());
    super::helpers::run_hook_process(&mut cmd, json_input.as_bytes())
        .status
        .code()
        .unwrap_or(-1)
}

#[path = "hooks_commit_filter_cases.rs"]
mod cases;
