//! Tests for hook installation

use crate::fs::permissions::constants::{
    HOOK_COMMON, HOOK_CONTAINMENT, HOOK_LOOM_RELAY_STOP, HOOK_STAGE_LOOKUP, HOOK_WORKTREE_POLICY,
    HOOK_WORKTREE_POLICY_LOADER,
};
use crate::fs::permissions::hooks::install_loom_hooks_to;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_embedded_relay_stop_hook_is_valid() {
    assert!(HOOK_LOOM_RELAY_STOP.starts_with("#!/usr/bin/env bash"));
    assert!(HOOK_LOOM_RELAY_STOP.contains("/_relay_kinds.sh"));
    assert!(HOOK_LOOM_RELAY_STOP.contains("hook idle-stop"));
    // The shared helpers other guards use for worktree and stage lookup.
    assert!(HOOK_COMMON.contains("/_containment.sh"));
    assert!(HOOK_COMMON.contains("/_stage_lookup.sh"));
    assert!(HOOK_CONTAINMENT.contains("loom_current_worktree()"));
    assert!(HOOK_STAGE_LOOKUP.contains("loom_find_stage_file()"));
    assert!(HOOK_STAGE_LOOKUP.contains("loom_stage_status()"));
}

#[test]
fn test_install_loom_hooks_creates_hook_files() {
    let temp_dir = TempDir::new().unwrap();
    let hooks_dir = temp_dir.path().join("hooks/loom");

    let result = install_loom_hooks_to(&hooks_dir);
    assert!(result.is_ok());

    // Check hooks are installed to the temp directory
    let relay_stop_path = hooks_dir.join("loom-relay-stop.sh");
    assert!(relay_stop_path.exists());
    let content = fs::read_to_string(&relay_stop_path).unwrap();
    assert_eq!(content, HOOK_LOOM_RELAY_STOP);
    assert!(content.contains("/_relay_kinds.sh"));
    assert!(content.contains("hook idle-stop"));
    for (filename, expected) in [
        ("_common.sh", HOOK_COMMON),
        ("_containment.sh", HOOK_CONTAINMENT),
        ("_stage_lookup.sh", HOOK_STAGE_LOOKUP),
    ] {
        assert_eq!(
            fs::read_to_string(hooks_dir.join(filename)).unwrap(),
            expected
        );
    }

    // Check worktree hooks exist
    assert!(hooks_dir.join("post-tool-use.sh").exists());
    assert!(hooks_dir.join("session-start.sh").exists());
}

#[test]
fn worktree_policy_upgrade_repairs_assets_and_preserves_user_files() {
    let temp = TempDir::new().unwrap();
    let hooks = temp.path();
    install_loom_hooks_to(hooks).unwrap();
    fs::write(hooks.join("worktree-policy.json"), "{}").unwrap();
    fs::remove_file(hooks.join("_worktree_policy.sh")).unwrap();
    fs::write(hooks.join("custom-user-hook.sh"), "user content").unwrap();

    assert_eq!(
        crate::fs::permissions::drift::hook_scripts_needing_install(hooks),
        ["_worktree_policy.sh", "worktree-policy.json"]
    );
    assert_eq!(install_loom_hooks_to(hooks).unwrap(), 2);
    for (name, expected) in [
        ("worktree-policy.json", HOOK_WORKTREE_POLICY),
        ("_worktree_policy.sh", HOOK_WORKTREE_POLICY_LOADER),
        ("custom-user-hook.sh", "user content"),
    ] {
        assert_eq!(fs::read_to_string(hooks.join(name)).unwrap(), expected);
    }
    assert!(crate::fs::permissions::drift::hook_scripts_needing_install(hooks).is_empty());
}
