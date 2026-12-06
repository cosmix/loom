//! Adversarial regression tests for security-sensitive hook policy.

use crate::fs::permissions::constants::{
    HOOK_BOUNDED, HOOK_COMMON, HOOK_POST_TOOL_HEARTBEAT, HOOK_POST_TOOL_USE,
    HOOK_PROGRESS_CLASSIFICATION, HOOK_READ_DISCIPLINE, HOOK_READ_LEDGER, HOOK_WORKTREE_FILE_GUARD,
};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;
use std::process::Output;

#[path = "policy_tests_fixture.rs"]
mod fixture;
use fixture::{run_hook, HookFixture};

fn file_call(fixture: &HookFixture, tool: &str, path: &str) -> Output {
    let script = fixture.install("worktree-file-guard.sh", HOOK_WORKTREE_FILE_GUARD);
    let key = if matches!(tool, "Glob" | "Grep") {
        "path"
    } else {
        "file_path"
    };
    run_hook(
        &script,
        &fixture.worktree,
        &[("HOME", &fixture.home)],
        &json!({"tool_name": tool, "tool_input": {(key): path}}),
    )
}

#[test]
fn file_guard_rejects_absolute_host_paths_and_credentials() {
    let fixture = HookFixture::new();
    assert_eq!(
        file_call(&fixture, "Write", fixture.outside.to_str().unwrap())
            .status
            .code(),
        Some(2)
    );

    let credentials = fixture.home.join(".claude/.credentials.json");
    fs::create_dir_all(credentials.parent().unwrap()).unwrap();
    fs::write(credentials, "secret").unwrap();
    assert_eq!(
        file_call(&fixture, "Read", "~/.claude/.credentials.json")
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn file_guard_rejects_symlink_leaf_and_prefix_sibling() {
    let fixture = HookFixture::new();
    let link = fixture.worktree.join("escape-link");
    symlink(&fixture.outside, &link).unwrap();

    assert_eq!(
        file_call(&fixture, "Read", link.to_str().unwrap())
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        file_call(
            &fixture,
            "Edit",
            fixture.sibling.join("file.txt").to_str().unwrap(),
        )
        .status
        .code(),
        Some(2)
    );
}

#[test]
fn file_guard_allows_normal_worktree_file_but_denies_capability_tokens() {
    let fixture = HookFixture::new();
    fs::write(fixture.worktree.join("inside.txt"), "inside").unwrap();
    fs::write(fixture.work_dir.join("admin.token"), "token").unwrap();

    assert!(file_call(&fixture, "Read", "inside.txt").status.success());
    assert_eq!(
        file_call(&fixture, "Read", ".loom/work/admin.token")
            .status
            .code(),
        Some(2)
    );
    assert!(file_call(&fixture, "Write", ".loom/work/handoffs/state.md")
        .status
        .success());
    for protected in [
        ".loom/work/memory/forged.md",
        ".loom/work/disputes/stage/1/verdict.md",
    ] {
        assert_eq!(
            file_call(&fixture, "Write", protected).status.code(),
            Some(2),
            "direct write unexpectedly authorized for {protected}"
        );
    }
}

#[test]
fn post_tool_hook_persists_only_a_private_heartbeat() {
    let fixture = HookFixture::new();
    let script = fixture.install("post-tool-use.sh", HOOK_POST_TOOL_USE);
    let payload = json!({
        "tool_name": "Bash",
        "tool_input": {"command": "true"},
        "tool_result": {"output": "TOP-SECRET-VALUE", "is_error": false, "exit_code": 0}
    });
    let envs = [
        ("LOOM_STAGE_ID", Path::new("stage")),
        ("LOOM_SESSION_ID", Path::new("session")),
        ("LOOM_WORK_DIR", fixture.work_dir.as_path()),
    ];
    assert!(run_hook(&script, &fixture.worktree, &envs, &payload)
        .status
        .success());

    let heartbeat = fixture.work_dir.join("heartbeat/stage.json");
    let content = fs::read_to_string(&heartbeat).unwrap();
    assert!(!content.contains("TOP-SECRET-VALUE"));
    let heartbeat_json: Value = serde_json::from_str(&content).unwrap();
    assert_eq!(heartbeat_json["activity_kind"], "progress");
    assert_eq!(heartbeat_json["progress_at"], heartbeat_json["timestamp"]);
    assert_eq!(
        fs::metadata(&heartbeat).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!fixture.work_dir.join("tool-events.jsonl").exists());

    let victim = fixture._temp.path().join("victim");
    fs::write(&victim, "unchanged").unwrap();
    let events = fixture.work_dir.join("tool-events.jsonl");
    symlink(&victim, &events).unwrap();
    assert!(run_hook(&script, &fixture.worktree, &envs, &payload)
        .status
        .success());
    assert_eq!(fs::read_to_string(victim).unwrap(), "unchanged");
    assert!(!HOOK_WORKTREE_FILE_GUARD.contains("worktree-file-guard-debug"));
}
