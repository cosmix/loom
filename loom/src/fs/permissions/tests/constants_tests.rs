//! Tests for permission constants

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

use crate::fs::permissions::constants::{
    HOOK_LIFECYCLE, HOOK_POST_TOOL_HEARTBEAT, HOOK_PROGRESS_CLASSIFICATION, HOOK_TEAMMATE_IDLE,
    LOOM_HOOKS, LOOM_PERMISSIONS, LOOM_PERMISSIONS_WORKTREE, RETIRED_HOOK_ASSETS,
};
use crate::fs::permissions::hooks::loom_hooks_config;
use crate::fs::permissions::is_loom_guard_command;

const INSTALL_SH: &str = include_str!("../../../../../install.sh");

#[test]
fn global_hook_registrations_hold_the_subagent_start_command_configure_writes() {
    let mut settings = serde_json::Map::new();
    crate::fs::permissions::configure_loom_hooks(&mut settings).unwrap();
    let written = settings["hooks"]["SubagentStart"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_string();

    let registrations = crate::fs::permissions::global_hook_registrations();

    assert!(!registrations.is_empty());
    assert!(
        registrations.contains(&(
            "SubagentStart".to_string(),
            "subagent-start.sh".to_string(),
            written
        )),
        "{registrations:?}"
    );
    assert!(registrations
        .iter()
        .all(|(_, _, command)| !is_loom_guard_command(command)));
}

/// Only script handlers are registrations: a guard command (`loom hook run
/// <name>`) names no script, and the exact (event, script) set pins which
/// events carry script handlers.
#[test]
fn global_hook_registrations_list_exactly_the_script_handlers() {
    let registrations = crate::fs::permissions::global_hook_registrations();

    assert!(
        registrations
            .iter()
            .all(|(_, _, command)| !command.contains(" hook run ")),
        "{registrations:?}"
    );
    let pairs: BTreeSet<(&str, &str)> = registrations
        .iter()
        .map(|(event, script, _)| (event.as_str(), script.as_str()))
        .collect();
    let expected: BTreeSet<(&str, &str)> = [
        ("PreToolUse", "ask-user-pre.sh"),
        ("PreToolUse", "worktree-file-guard.sh"),
        ("PreToolUse", "plans-path-guard.sh"),
        ("PreToolUse", "credential-guard.sh"),
        ("PreToolUse", "no-preexisting-failures.sh"),
        ("PreToolUse", "spawn-guard.sh"),
        ("PreToolUse", "read-guard.sh"),
        ("PreToolUse", "stage-terminal-guard.sh"),
        ("PostToolUse", "ask-user-post.sh"),
        ("Stop", "loom-relay-stop.sh"),
        ("UserPromptSubmit", "skill-trigger.sh"),
        ("UserPromptSubmit", "user-prompt-context.sh"),
        ("SessionStart", "knowledge-orient.sh"),
        ("SubagentStart", "subagent-start.sh"),
    ]
    .into_iter()
    .collect();
    assert_eq!(pairs, expected);
}

/// A hooks directory with a space is shell-quoted into one word; the script
/// name must come from that word, not from its last whitespace-split piece.
#[test]
fn global_hook_registrations_name_the_script_of_a_quoted_command() {
    let registrations =
        crate::fs::permissions::global_hook_registrations_for("/home/a b/.claude/hooks/loom");

    let quoted = "'/home/a b/.claude/hooks/loom/subagent-start.sh'";
    assert!(
        registrations.contains(&(
            "SubagentStart".to_string(),
            "subagent-start.sh".to_string(),
            quoted.to_string()
        )),
        "{registrations:?}"
    );
}

#[test]
fn teammate_idle_hook_is_embedded() {
    assert!(LOOM_HOOKS.contains(&("teammate-idle.sh", HOOK_TEAMMATE_IDLE)));
}

/// An installed script that sources `_x.sh` by name breaks silently when `_x.sh`
/// has no `LOOM_HOOKS` row: the repo hook tests run from the source tree and
/// never see the gap.
#[test]
fn every_library_an_embedded_script_sources_is_embedded() {
    let sourced = regex::Regex::new(r"/(_[A-Za-z0-9_-]+\.(?:sh|py|txt))\b").unwrap();
    let names: BTreeSet<&str> = LOOM_HOOKS.iter().map(|(name, _)| *name).collect();
    for (script, content) in LOOM_HOOKS {
        for library in sourced.captures_iter(content) {
            assert!(
                names.contains(&library[1]),
                "{script} sources {}, which has no LOOM_HOOKS row",
                &library[1]
            );
        }
    }
}

/// Install deletes every retired asset, so a name in both lists would remove a
/// hook that install had just written.
#[test]
fn no_retired_hook_asset_is_still_installed() {
    for name in RETIRED_HOOK_ASSETS {
        assert!(
            LOOM_HOOKS.iter().all(|(script, _)| script != name),
            "{name} is both retired and in LOOM_HOOKS"
        );
    }
}

#[test]
fn lifecycle_library_is_embedded() {
    assert!(LOOM_HOOKS.contains(&("_lifecycle.sh", HOOK_LIFECYCLE)));
    assert!(LOOM_HOOKS.contains(&("_progress-classification.sh", HOOK_PROGRESS_CLASSIFICATION)));
    assert!(LOOM_HOOKS.contains(&("_post-tool-heartbeat.sh", HOOK_POST_TOOL_HEARTBEAT)));
}

#[test]
fn test_loom_permissions_constant() {
    // Main repo permissions - tightened to minimum necessary
    assert!(LOOM_PERMISSIONS.contains(&"Bash(loom *)"));
    assert!(LOOM_PERMISSIONS.contains(&"Read(.loom/work/**)"));
    // Only CLAUDE.md files, not all of .claude/
    assert!(LOOM_PERMISSIONS.contains(&"Read(.claude/CLAUDE.md)"));
    assert!(LOOM_PERMISSIONS.contains(&"Read(~/.claude/CLAUDE.md)"));
    // Loom hooks only, not all hooks
    assert!(LOOM_PERMISSIONS.contains(&"Read(~/.claude/hooks/loom/**)"));
}

#[test]
fn test_worktree_permissions_constant() {
    // Worktree permissions - same tightened set
    assert!(LOOM_PERMISSIONS_WORKTREE.contains(&"Read(.loom/work/**)"));
    // Only CLAUDE.md files, not all of .claude/
    assert!(LOOM_PERMISSIONS_WORKTREE.contains(&"Read(.claude/CLAUDE.md)"));
    assert!(LOOM_PERMISSIONS_WORKTREE.contains(&"Read(~/.claude/CLAUDE.md)"));
    // Loom hooks only
    assert!(LOOM_PERMISSIONS_WORKTREE.contains(&"Read(~/.claude/hooks/loom/**)"));
    assert!(LOOM_PERMISSIONS_WORKTREE.contains(&"Bash(loom *)"));
}

#[test]
fn loom_permission_constants_never_grant_a_write_rule() {
    // Claude Code's file permission check consults only `Edit(path)` rules. A
    // `Write(path)` allow grants nothing and prints a warning at every session
    // start — and these constants are copied verbatim into every worktree's
    // settings.json, so one entry here means one warning per stage session.
    for (name, perms) in [
        ("LOOM_PERMISSIONS", LOOM_PERMISSIONS),
        ("LOOM_PERMISSIONS_WORKTREE", LOOM_PERMISSIONS_WORKTREE),
    ] {
        assert!(
            !perms.iter().any(|p| p.starts_with("Write(")),
            "{name} must not contain an inert Write(...) grant, got: {perms:?}"
        );
        // Nor the broad Edit form it would tempt: `Edit(.loom/work/**)`
        // re-exposes `.loom/work/admin.token` and `.loom/work/user.token` (S-1).
        assert!(
            !perms.contains(&"Edit(.loom/work/**)"),
            "{name} must not grant a broad edit over the .loom/work root"
        );
    }
}

#[test]
fn loom_permission_constants_never_grant_a_handoff_edit_rule() {
    // Handoffs used to be the one `.loom/work` subtree a file tool could
    // write directly. State changes now travel through the relay hook
    // (CLAUDE.md rule 11), so no spelling of this grant may remain.
    for (name, perms) in [
        ("LOOM_PERMISSIONS", LOOM_PERMISSIONS),
        ("LOOM_PERMISSIONS_WORKTREE", LOOM_PERMISSIONS_WORKTREE),
    ] {
        let handoff_edit = "Edit(.loom/work/handoffs/**)";
        assert!(
            !perms.contains(&handoff_edit),
            "{name} must not grant {handoff_edit}"
        );
    }
}

/// A hook script has up to THREE registration sites; missing any one of them
/// is a silent-death bug -- the script never runs even though every other
/// site looks correct. The checklist for the next hook added:
///
///  1. `fs/permissions/constants.rs`: a `HOOK_*` constant (`include_str!`)
///  2. `fs/permissions/constants.rs`: a `LOOM_HOOKS` row naming that constant
///  3. EITHER `fs/permissions/hooks/config.rs`'s `pre_tool_hooks()` (a global
///     PreToolUse hook) OR `loom/src/hooks/config.rs`'s `HookEvent` enum + `all()` (a
///     per-session hook) -- whichever kind this hook is. A sourced LIBRARY
///     (`_common.sh`, `_lifecycle.sh`, `_read_discipline.sh`,
///     `_read_ledger.sh`, `_progress-classification.sh`,
///     `_post-tool-heartbeat.sh`) is never invoked directly
///     and needs no third site.
///
/// `loom_hooks_config_only_names_embedded_hooks` pins site 3's global half
/// against sites 1-2; `hooks_tests.rs::test_hook_event_scripts_are_all_embedded`
/// pins site 3's per-session half against sites 1-2.
// Per-asset preservation coverage moved to loom/src/assets/tests.rs when
// install.sh began delegating asset placement to the binary.
#[test]
fn install_sh_delegates_asset_placement_to_the_binary() {
    assert_eq!(
        INSTALL_SH
            .matches(r#""$loom_bin" install-assets --skills "$SKILLS_MODE""#)
            .count(),
        1,
        "install.sh must contain exactly one literal asset-placement delegation"
    );
    assert_eq!(
        INSTALL_SH.matches("install-assets --skills").count(),
        1,
        "install.sh must contain install-assets --skills exactly once"
    );
}

#[test]
fn install_sh_carries_no_per_asset_copy_loops() {
    assert!(
        !INSTALL_SH.contains("all_hooks"),
        "all_hooks reappeared in install.sh"
    );
    assert!(
        !INSTALL_SH.contains("agents.zip"),
        "agents.zip reappeared in install.sh"
    );
    assert!(
        !INSTALL_SH.contains("skills.zip"),
        "skills.zip reappeared in install.sh"
    );
    assert!(
        !INSTALL_SH.contains("download_and_extract_zip"),
        "download_and_extract_zip reappeared in install.sh"
    );
    assert!(
        !INSTALL_SH.contains("update_completions"),
        "update_completions reappeared in install.sh"
    );
    assert!(
        !INSTALL_SH.contains("cleanup_backups"),
        "cleanup_backups reappeared in install.sh"
    );
}

#[test]
fn install_sh_still_validates_the_skills_flag() {
    let temp = TempDir::new().unwrap();
    let installer_path = temp.path().join("install.sh");
    let home = temp.path().join("home");
    fs::write(&installer_path, INSTALL_SH).unwrap();
    fs::create_dir_all(&home).unwrap();

    let bogus = Command::new("bash")
        .arg("-c")
        .arg(r#"source "$INSTALL_SH_PATH"; parse_args --skills bogus"#)
        .env("HOME", &home)
        .env("INSTALL_SH_PATH", &installer_path)
        .env("LOOM_INSTALL_LIB_ONLY", "1")
        .output()
        .unwrap();
    assert!(
        !bogus.status.success(),
        "parse_args must reject an invalid --skills value; stderr: {}",
        String::from_utf8_lossy(&bogus.stderr)
    );

    let all = Command::new("bash")
        .arg("-c")
        .arg(r#"source "$INSTALL_SH_PATH"; parse_args --skills all; printf '%s' "$SKILLS_MODE""#)
        .env("HOME", &home)
        .env("INSTALL_SH_PATH", &installer_path)
        .env("LOOM_INSTALL_LIB_ONLY", "1")
        .output()
        .unwrap();
    assert!(
        all.status.success(),
        "parse_args must accept --skills all; stderr: {}",
        String::from_utf8_lossy(&all.stderr)
    );
    assert_eq!(all.stdout, b"all", "--skills all must set SKILLS_MODE=all");
}

/// Materialize a copy of `install.sh`, a stub `loom` binary that logs its
/// argv, and the `$HOME` both run under. Returns `(temp, installer_path,
/// home, argv_log)`; the caller must keep `temp` alive for the paths to
/// remain valid.
#[cfg(unix)]
fn stage_install_sh_with_stub_binary() -> (TempDir, PathBuf, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().unwrap();
    let installer_path = temp.path().join("install.sh");
    let home = temp.path().join("home");
    let loom_bin = home.join(".local/bin/loom");
    let argv_log = temp.path().join("argv");
    fs::write(&installer_path, INSTALL_SH).unwrap();
    fs::create_dir_all(loom_bin.parent().unwrap()).unwrap();
    fs::write(
        &loom_bin,
        r#"#!/usr/bin/env bash
echo "$@" >> "$LOOM_STUB_ARGV_LOG"
"#,
    )
    .unwrap();
    fs::set_permissions(&loom_bin, fs::Permissions::from_mode(0o755)).unwrap();

    (temp, installer_path, home, argv_log)
}

/// Shared invariants for the two `main` invocation tests below: exactly one
/// `install-assets --skills <mode>` call, it is the last loom invocation, and
/// neither asset directory was created by the shell installer itself.
fn assert_single_install_assets_delegation(
    output: &std::process::Output,
    argv_log: &Path,
    home: &Path,
) {
    assert!(
        output.status.success(),
        "main --skills core failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let calls = fs::read_to_string(argv_log)
        .expect("the temporary loom stub must receive installer invocations")
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(
        calls.last().map(String::as_str),
        Some("install-assets --skills core"),
        "the final loom invocation must delegate assets using the resolved skills mode"
    );
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.contains("install-assets --skills"))
            .count(),
        1,
        "install.sh must invoke install-assets --skills exactly once"
    );

    for asset_dir in [".claude", ".codex", ".gemini"].map(|dir| home.join(dir)) {
        assert!(
            !asset_dir.exists() || fs::read_dir(&asset_dir).unwrap().next().is_none(),
            "the shell installer must not create assets at {}",
            asset_dir.display()
        );
    }
}

#[test]
fn install_sh_invokes_the_binary_exactly_once_with_the_resolved_mode() {
    let (_temp, installer_path, home, argv_log) = stage_install_sh_with_stub_binary();

    let output = Command::new("bash")
        .arg("-c")
        .arg(
            r#"source "$INSTALL_SH_PATH"; check_runtime_tools() { :; }; install_loom_local() { :; }; install_loom_remote() { :; }; confirm_overwrites() { return 0; }; main --skills core"#,
        )
        .env("HOME", &home)
        .env("INSTALL_SH_PATH", &installer_path)
        .env("LOOM_INSTALL_LIB_ONLY", "1")
        .env("LOOM_STUB_ARGV_LOG", &argv_log)
        .output()
        .unwrap();

    assert_single_install_assets_delegation(&output, &argv_log, &home);
}

/// Same invariants, but from a local checkout (SCRIPT_DIR has `agents/` and
/// `skills/` beside install.sh) so `is_curl_pipe` is false and `main` takes
/// the `install_loom_local`/`confirm_overwrites` branch instead of the
/// curl-pipe/remote branch the test above exercises.
#[test]
fn install_sh_invokes_the_binary_exactly_once_from_a_local_checkout() {
    let (_temp, installer_path, home, argv_log) = stage_install_sh_with_stub_binary();
    let script_dir = installer_path.parent().unwrap();
    fs::create_dir_all(script_dir.join("agents")).unwrap();
    fs::create_dir_all(script_dir.join("skills")).unwrap();
    // check_requirements() requires SCRIPT_DIR/loom to exist on the local-checkout path.
    fs::create_dir_all(script_dir.join("loom")).unwrap();

    let output = Command::new("bash")
        .arg("-c")
        .arg(
            r#"source "$INSTALL_SH_PATH"; check_runtime_tools() { :; }; install_loom_local() { :; }; install_loom_remote() { :; }; confirm_overwrites() { return 0; }; main --skills core"#,
        )
        .env("HOME", &home)
        .env("INSTALL_SH_PATH", &installer_path)
        .env("LOOM_INSTALL_LIB_ONLY", "1")
        .env("LOOM_STUB_ARGV_LOG", &argv_log)
        .output()
        .unwrap();

    assert_single_install_assets_delegation(&output, &argv_log, &home);
}

/// Regression test for a typo in `fs/permissions/hooks/config.rs`'s global
/// `pre_tool_hooks()`/`build()` list registering a script name that names no
/// embedded `HOOK_*` constant: nothing else notices, since `loom_hooks_config`
/// just formats whatever basename it is given into a command path.
#[test]
fn loom_hooks_config_only_names_embedded_hooks() {
    let config = loom_hooks_config().unwrap();
    let loom_hook_names: BTreeSet<&str> = LOOM_HOOKS.iter().map(|(name, _)| *name).collect();

    let Value::Object(events) = &config else {
        panic!("loom_hooks_config() did not return a JSON object");
    };
    for (event, entries) in events {
        for entry in entries.as_array().unwrap_or_else(|| {
            panic!("loom_hooks_config()[{event}] is not an array");
        }) {
            let commands = entry["hooks"].as_array().unwrap_or_else(|| {
                panic!("loom_hooks_config()[{event}] entry has no \"hooks\" array");
            });
            for command_entry in commands {
                let command = command_entry["command"].as_str().unwrap_or_else(|| {
                    panic!("loom_hooks_config()[{event}] hook entry has no \"command\" string");
                });
                // A built-in guard runs the binary and names no script.
                if is_loom_guard_command(command) {
                    continue;
                }
                let basename = command.rsplit('/').next().unwrap_or(command);
                assert!(
                    loom_hook_names.contains(basename),
                    "loom_hooks_config()[{event}] registers '{command}' but \
                     '{basename}' is not in LOOM_HOOKS (fs/permissions/constants.rs) \
                     - it would never be installed to ~/.claude/hooks/loom/. Add a \
                     HOOK_* const and LOOM_HOOKS row for it, or fix the typo in \
                     fs/permissions/hooks/config.rs."
                );
            }
        }
    }
}
