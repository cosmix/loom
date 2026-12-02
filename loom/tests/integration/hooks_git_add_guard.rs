//! Integration tests for the git-add-guard hook.
//!
//! The guard exists to stop `.loom/work` - a symlink to shared orchestration state -
//! from being staged, and to stop blanket staging (`-A`, `--all`, `.`).
//!
//! It must do that WITHOUT blocking legitimate specific-file staging. The
//! regression these tests pin: `strip_embedded_content` only strips single-line
//! `-m` bodies, and `.` matches newlines in bash's `=~`, so an unbounded `.*`
//! let a multi-line commit MESSAGE satisfy the danger patterns. Staging named
//! files was blocked whenever the body contained "-A" (as inside
//! "Co-Authored-By") or the string ".loom/work" - with a diagnostic naming patterns
//! the command never used.
//!
//! These tests run `loom hook run git-add-guard` over a payload on stdin.

use std::process::Command;
use tempfile::TempDir;

/// A temp directory holding a shim that runs the git-add-guard, and its path.
fn setup_hook() -> (TempDir, std::path::PathBuf) {
    let temp = TempDir::new().expect("create temp dir");
    let hook_path = super::helpers::write_guard_shim(temp.path(), "git-add-guard");
    (temp, hook_path)
}

/// Run the hook against a Bash command; return its exit code (0 allow, 2 block).
fn run_hook(hook_path: &std::path::Path, command: &str) -> i32 {
    let json_input = format!(
        r#"{{"tool_name": "Bash", "tool_input": {{"command": {}}}}}"#,
        serde_json::to_string(command).expect("encode command")
    );

    let mut cmd = Command::new("bash");
    super::helpers::clear_relay_env(&mut cmd);
    cmd.arg(hook_path);
    super::helpers::run_hook_process(&mut cmd, json_input.as_bytes())
        .status
        .code()
        .unwrap_or(-1)
}

// =============================================================================
// Blocks the genuinely dangerous patterns (exit 2)
// =============================================================================

#[test]
fn git_add_guard_blocks_stage_all_short_flag() {
    let (_temp, hook) = setup_hook();
    assert_eq!(run_hook(&hook, "git add -A"), 2);
}

#[test]
fn git_add_guard_blocks_stage_all_long_flag() {
    let (_temp, hook) = setup_hook();
    assert_eq!(run_hook(&hook, "git add --all"), 2);
}

#[test]
fn git_add_guard_blocks_stage_current_directory() {
    let (_temp, hook) = setup_hook();
    assert_eq!(run_hook(&hook, "git add ."), 2);
}

#[test]
fn git_add_guard_blocks_flag_after_a_path() {
    let (_temp, hook) = setup_hook();
    assert_eq!(run_hook(&hook, "git add src/main.rs -A"), 2);
}

#[test]
fn git_add_guard_blocks_explicit_work_dir() {
    let (_temp, hook) = setup_hook();
    // `.work` is an ordinary project directory, not loom state.
    assert_eq!(run_hook(&hook, "git add .work"), 0);
    assert_eq!(run_hook(&hook, "git add src/main.rs .work/config.toml"), 0);
    // The `.loom/work` state root (Pattern 4).
    assert_eq!(run_hook(&hook, "git add .loom/work"), 2);
    assert_eq!(
        run_hook(&hook, "git add src/main.rs .loom/work/config.toml"),
        2
    );
}

// =============================================================================
// Allows legitimate staging (exit 0) - the false-positive regressions
// =============================================================================

#[test]
fn git_add_guard_allows_specific_files() {
    let (_temp, hook) = setup_hook();
    assert_eq!(run_hook(&hook, "git add src/main.rs src/lib.rs"), 0);
}

#[test]
fn git_add_guard_allows_multiline_message_mentioning_attribution() {
    let (_temp, hook) = setup_hook();
    // "Co-Authored-By" contains "-A". Before the fix the unbounded `.*` reached
    // it across the newline and blocked the staging.
    let cmd = "git add loom-hooks/read-guard.sh\n\
               git commit -q -m \"fix(hooks): tighten the guard\n\
               \n\
               Explain that a Co-Authored-By trailer must never be added.\"";
    assert_eq!(run_hook(&hook, cmd), 0);
}

#[test]
fn git_add_guard_allows_multiline_message_mentioning_the_state_dir() {
    let (_temp, hook) = setup_hook();
    // Describing .loom/work in a commit body is not staging it.
    let cmd = "git add loom/src/fs/mod.rs\n\
               git commit -q -m \"fix(fs): correct state path handling\n\
               \n\
               The loader resolved .loom/work/stages relative to the wrong root.\"";
    assert_eq!(run_hook(&hook, cmd), 0);
}

#[test]
fn git_add_guard_allows_paths_containing_a_hyphen_a_token() {
    let (_temp, hook) = setup_hook();
    // `-A` must be its own argument; it is a substring here, not a flag.
    assert_eq!(run_hook(&hook, "git add src/-Analysis.rs"), 0);
}

#[test]
fn git_add_guard_allows_workspace_lookalike_paths() {
    let (_temp, hook) = setup_hook();
    // .workspace / .working are ordinary project directories
    assert_eq!(run_hook(&hook, "git add .workspace/config.toml"), 0);
}

#[test]
fn git_add_guard_allows_loom_cache_not_mistaken_for_loom_work() {
    let (_temp, hook) = setup_hook();
    // .loom/cache is loom state, but not the shared .loom/work symlink.
    assert_eq!(run_hook(&hook, "git add .loom/cache/graph.db"), 0);
}
