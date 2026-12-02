//! Tests for deny rule pruning and migration.

use crate::fs::permissions::settings::ensure_loom_hooks_local;
use crate::fs::permissions::write_rules::{migrate_inert_write_denies, prune_loom_read_denies};
use serde_json::{json, Value};
use std::fs;
use tempfile::TempDir;

#[test]
fn test_migrate_inert_write_denies_rewrites_drops_and_passes_through() {
    let rules: Vec<String> = [
        "Write(~/.bashrc)",            // rewritten to the enforceable form
        "Write(**)",                   // blanket: dropped, never enforced
        "Write(*)",                    // blanket: dropped
        "Write(../../**)",             // parent traversal: dropped
        "Write(doc/loom/knowledge/x)", // knowledge write channel: dropped
        "Edit(.loom/work/stages/**)",  // already enforceable: untouched
        "Write(.loom/work/stages/**)", // collapses onto the Edit above
        "Read(~/.ssh/**)",             // not a write rule: untouched
        "Bash(rm -rf:*)",              // not a file rule at all: untouched
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    assert_eq!(
        migrate_inert_write_denies(&rules),
        vec![
            "Edit(~/.bashrc)",
            "Edit(.loom/work/stages/**)",
            "Read(~/.ssh/**)",
            "Bash(rm -rf:*)",
        ]
    );
}

#[test]
fn test_prune_loom_read_denies_removes_every_loom_written_shape() {
    // Every `Read(...)` deny loom has ever written: the current parent-glob
    // token deny, a stale plain-absolute one, a stale relative one, and the
    // five OS-sandbox credential mirrors. An operator's own `Read(...)` deny,
    // and every non-`Read` entry, must survive untouched.
    let mut settings = json!({
        "permissions": {
            "deny": [
                "Read(//home/you/src/*/.loom/work/admin.token)",
                "Read(//home/you/src/app/.loom/work/admin.token)",
                "Read(.loom/work/user.token)",
                "Read(~/.ssh/**)",
                "Read(~/.aws/**)",
                "Read(~/.config/gcloud/**)",
                "Read(~/.gnupg/**)",
                "Read(~/.claude/.credentials.json)",
                "Read(secrets/**)",
                "Bash(rm -rf:*)"
            ]
        }
    });

    let changed = prune_loom_read_denies(settings.as_object_mut().unwrap());
    assert!(changed);

    let deny: Vec<&str> = settings["permissions"]["deny"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert_eq!(
        deny,
        vec!["Read(secrets/**)", "Bash(rm -rf:*)"],
        "only loom-written Read(...) denies may be pruned, got: {deny:?}"
    );
}

#[test]
fn test_ensure_loom_hooks_local_heals_inert_write_denies() {
    // `loom init` / `loom repair` heal an already-polluted local file rather
    // than waiting for the next stage spawn to regenerate it.
    let temp_dir = TempDir::new().unwrap();
    let repo_root = temp_dir.path();
    let claude_dir = repo_root.join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();

    let polluted = json!({
        "permissions": {
            "deny": [
                "Write(**)",
                "Write(.loom/work/sessions/**)",
                "Edit(.loom/work/stages/**)",
                "Write(.loom/work/stages/**)"
            ]
        }
    });
    fs::write(
        claude_dir.join("settings.local.json"),
        serde_json::to_string_pretty(&polluted).unwrap(),
    )
    .unwrap();

    ensure_loom_hooks_local(repo_root).unwrap();

    let content = fs::read_to_string(claude_dir.join("settings.local.json")).unwrap();
    let settings: Value = serde_json::from_str(&content).unwrap();
    let deny = settings["permissions"]["deny"].as_array().unwrap();
    let deny_strs: Vec<&str> = deny.iter().filter_map(|v| v.as_str()).collect();

    assert_eq!(
        deny_strs,
        vec!["Edit(.loom/work/sessions/**)", "Edit(.loom/work/stages/**)"],
        "blanket deny dropped, the rest migrated and collapsed onto the \
         Edit(...) entry already present"
    );
}
