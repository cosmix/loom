//! Tests for hooks configuration.

use crate::fs::permissions::constants::{
    HOOK_SPAWN_GUARD, HOOK_SUBAGENT_PREAMBLE, HOOK_SUBAGENT_START, LOOM_HOOKS, RETIRED_HOOK_ASSETS,
};
use crate::fs::permissions::hooks::loom_hooks_config;
use crate::fs::permissions::settings::ensure_loom_permissions_to;
use crate::hooks::HookEvent;
use serde_json::{json, Value};
use tempfile::TempDir;

#[test]
fn test_hooks_config_structure() {
    let hooks = loom_hooks_config().unwrap();
    let pre_tool = hooks["PreToolUse"].as_array().unwrap();
    let expected_prefix = [
        ("AskUserQuestion", "ask-user-pre.sh"),
        ("Bash", "hook run prefer-modern-tools"),
        ("Bash", "hook run graph-answer"),
        ("Bash", "hook run commit-filter"),
        ("Bash", "hook run git-add-guard"),
        ("Bash", "hook run worktree-isolation"),
        ("Edit", "worktree-file-guard.sh"),
        ("MultiEdit", "worktree-file-guard.sh"),
        ("Write", "worktree-file-guard.sh"),
        ("NotebookEdit", "worktree-file-guard.sh"),
        ("Edit", "plans-path-guard.sh"),
        ("MultiEdit", "plans-path-guard.sh"),
        ("Write", "plans-path-guard.sh"),
        ("Read", "worktree-file-guard.sh"),
        ("Glob", "worktree-file-guard.sh"),
        ("Grep", "worktree-file-guard.sh"),
    ];
    assert_eq!(pre_tool.len(), 48);
    for (entry, (matcher, script)) in pre_tool.iter().zip(expected_prefix) {
        assert_hook(entry, matcher, script);
    }
    assert!(contains_hook(pre_tool, "Task", "spawn-guard.sh"));
    assert!(contains_hook(pre_tool, "Agent", "spawn-guard.sh"));
    assert!(contains_hook(pre_tool, "Read", "read-guard.sh"));
    assert!(contains_hook(pre_tool, "Bash", "hook run poll-guard"));
    assert!(contains_hook(pre_tool, "Grep", "hook run graph-answer"));
    assert_sourced_libraries_not_registered(&hooks);
    assert!(contains_hook(
        pre_tool,
        "Bash",
        "hook run loom-control-complete"
    ));
    for matcher in ["Write", "Edit", "Task", "Agent"] {
        assert!(contains_hook(pre_tool, matcher, "stage-terminal-guard.sh"));
    }
    assert_notebook_edit_hooks(pre_tool);
    assert_multi_edit_hooks(pre_tool);
    assert_lifecycle_hooks(&hooks);
}

/// The unit queue refuses a held unit, so the earlier held-unit arm is gone: an
/// install removes its script, and no embedded hook is it or sources it.
#[test]
fn the_held_unit_arm_is_retired() {
    let arm = "_unit_claims.sh";
    assert!(RETIRED_HOOK_ASSETS.contains(&arm));
    for (name, content) in LOOM_HOOKS {
        assert_ne!(*name, arm, "{arm} is still installed");
        assert!(!content.contains(arm), "{name} still names {arm}");
    }
}

fn assert_sourced_libraries_not_registered(hooks: &Value) {
    for library in [
        "_read_discipline.sh",
        "_read_ledger.sh",
        "_progress-classification.sh",
        "_post-tool-heartbeat.sh",
        "_subagent-preamble.txt",
        "_relay_kinds.sh",
        "_unit_queue.sh",
    ] {
        let registered_globally = hooks
            .as_object()
            .unwrap()
            .values()
            .filter_map(Value::as_array)
            .flatten()
            .any(|entry| hook_command(entry).ends_with(library));
        assert!(!registered_globally, "{library} must remain sourced-only");

        let registered_for_session = HookEvent::all()
            .iter()
            .any(|event| event.script_name() == library);
        assert!(
            !registered_for_session,
            "{library} must remain sourced-only"
        );
    }
}

/// Matchers are exact tool names, so a guard registered only for `Edit` does
/// not see `MultiEdit` - which mutates files identically and carries the same
/// `tool_input.file_path`. Every guard wired to `Edit` must therefore also be
/// wired to `MultiEdit`, or that guard is bypassable by choosing the other
/// tool. This asserts the pairing as an invariant over the whole list rather
/// than a fixed set of names, so a guard added for `Edit` later cannot quietly
/// reopen the gap.
fn assert_multi_edit_hooks(pre_tool: &[Value]) {
    let edit_scripts: Vec<&str> = pre_tool
        .iter()
        .filter(|entry| entry["matcher"] == "Edit")
        .map(hook_command)
        .collect();
    assert!(
        !edit_scripts.is_empty(),
        "no Edit-matched hooks found - the pairing invariant would be vacuous"
    );
    for command in edit_scripts {
        let script = command.rsplit('/').next().unwrap();
        assert!(
            contains_hook(pre_tool, "MultiEdit", script),
            "{script} is registered for Edit but not for MultiEdit - MultiEdit bypasses it"
        );
    }
}

fn assert_notebook_edit_hooks(pre_tool: &[Value]) {
    for script in ["worktree-file-guard.sh", "stage-terminal-guard.sh"] {
        assert!(contains_hook(pre_tool, "NotebookEdit", script));
    }
    // `plans-path-guard.sh` and `no-preexisting-failures.sh` are NOT
    // registered for NotebookEdit: both extract `.tool_input.file_path` /
    // `.tool_input.content` and only act on Write/Edit tool calls, so wiring
    // them to NotebookEdit would be a no-op that never fires.
    assert!(!contains_hook(
        pre_tool,
        "NotebookEdit",
        "plans-path-guard.sh"
    ));
    assert!(!contains_hook(
        pre_tool,
        "NotebookEdit",
        "no-preexisting-failures.sh"
    ));
}

/// Pins the session-specific `HookEvent` surface (`loom/src/hooks/config.rs`).
/// A variant added to the enum without bumping this count is a silent
/// regression - this must be bumped deliberately, in the same change that
/// adds/removes an event, alongside `Display`, `script_name()` and `all()`.
#[test]
fn test_hook_event_surface_has_seven_events() {
    assert_eq!(
        HookEvent::all().len(),
        7,
        "HookEvent::all() surface changed - verify Display, script_name(), \
         and the shared session-event rules were all updated to match"
    );
}

/// Regression test for the "updated 3 of the 4 sites" failure mode: every
/// `HookEvent`'s `script_name()` must be embedded in `LOOM_HOOKS`
/// (`fs/permissions/constants.rs`), or `install_loom_hooks_to` never writes
/// the script to `~/.claude/hooks/loom/` even though a settings.json entry
/// (from the session capsule emitter) points at it.
#[test]
fn test_hook_event_scripts_are_all_embedded() {
    let embedded: Vec<&str> = LOOM_HOOKS.iter().map(|(name, _)| *name).collect();
    for event in HookEvent::all() {
        assert!(
            embedded.contains(&event.script_name()),
            "HookEvent::{event} names script '{}' which is missing from LOOM_HOOKS \
             in fs/permissions/constants.rs - it would never be installed",
            event.script_name()
        );
    }
}

/// `subagent-start.sh` delivers `_subagent-preamble.txt` read from its own
/// directory, so the file must install beside it. The spawn guard no longer
/// rewrites prompts for it.
#[test]
fn subagent_preamble_installs_beside_the_subagent_start_hook() {
    assert!(HOOK_SUBAGENT_START.contains("/_subagent-preamble.txt"));
    assert!(!HOOK_SPAWN_GUARD.contains("_subagent-preamble.txt"));
    assert!(LOOM_HOOKS.contains(&("_subagent-preamble.txt", HOOK_SUBAGENT_PREAMBLE)));
}

/// Claude Code refuses an Agent call whose input a hook rewrote in auto mode, so
/// the preamble travels as SubagentStart context in every session.
#[test]
fn the_global_table_registers_subagent_start_for_every_session() {
    let hooks = loom_hooks_config().unwrap();
    let entries = hooks["SubagentStart"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_hook(&entries[0], "*", "subagent-start.sh");
}

fn assert_lifecycle_hooks(hooks: &Value) {
    let post_tool = hooks["PostToolUse"].as_array().unwrap();
    assert_eq!(post_tool.len(), 1);
    assert_hook(&post_tool[0], "AskUserQuestion", "ask-user-post.sh");
    assert!(!contains_hook(
        post_tool,
        "Bash",
        "hook run loom-control-complete"
    ));

    let stop = hooks["Stop"].as_array().unwrap();
    assert_eq!(stop.len(), 1);
    assert_hook(&stop[0], "*", "loom-relay-stop.sh");

    let prompt = hooks["UserPromptSubmit"].as_array().unwrap();
    assert_eq!(prompt.len(), 2);
    assert_hook(&prompt[0], "*", "skill-trigger.sh");
    assert_hook(&prompt[1], "*", "user-prompt-context.sh");
}

fn contains_hook(entries: &[Value], matcher: &str, script: &str) -> bool {
    entries
        .iter()
        .any(|entry| entry["matcher"] == matcher && hook_command(entry).contains(script))
}

fn assert_hook(entry: &Value, matcher: &str, script: &str) {
    assert_eq!(entry["matcher"], matcher);
    assert!(hook_command(entry).contains(script));
}

fn hook_command(entry: &Value) -> &str {
    entry["hooks"][0]["command"].as_str().unwrap()
}

/// `credential-guard.sh` is what replaced the `Read(...)` permission deny
/// rules loom used to write. Those rules covered every path a file tool
/// could name, so a matcher missing here is a credential file the file
/// tools can reach again - and nothing else would notice, since
/// `sandbox.filesystem.denyRead` only ever bound Bash.
#[test]
fn test_credential_guard_registered_for_every_file_tool() {
    let hooks = loom_hooks_config().unwrap();
    let pre_tool = hooks["PreToolUse"].as_array().unwrap();

    for tool in [
        "Read",
        "Glob",
        "Grep",
        "Edit",
        "MultiEdit",
        "Write",
        "NotebookEdit",
    ] {
        let found = pre_tool.iter().any(|entry| {
            entry["matcher"] == tool && hook_command(entry).ends_with("credential-guard.sh")
        });
        assert!(
            found,
            "credential-guard.sh not registered as PreToolUse hook for matcher '{tool}'"
        );
    }
}

/// One entry per tool that opens a file. `Glob` lists names only.
#[test]
fn the_sensitive_files_guard_is_registered_for_every_opening_tool() {
    let hooks = loom_hooks_config().unwrap();
    let matchers: Vec<&str> = hooks["PreToolUse"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| hook_command(entry).ends_with(" hook run sensitive-files"))
        .map(|entry| entry["matcher"].as_str().unwrap())
        .collect();
    assert_eq!(
        matchers,
        [
            "Read",
            "Grep",
            "Edit",
            "MultiEdit",
            "Write",
            "NotebookEdit",
            "Bash"
        ]
    );
}

const FOREIGN_COMMAND: &str = "/home/user/.claude/hooks/my-custom-hook.sh";

/// Shared fixture for the two tests below: seed `.claude/settings.local.json`
/// with two duplicate pre-existing loom `UserPromptSubmit` hooks and one
/// FOREIGN (non-loom-path) hook, run the loom hooks merge (`hooks.rs`:
/// remove-all-loom-then-reappend, keyed on script basename), and return the
/// resulting `UserPromptSubmit` hook commands in order.
///
/// A fail-safe merge tested only in its happy direction (loom hooks get
/// added) proves nothing about whether a user's own hook survives it, so
/// this fixture backs one test per direction instead of a single test that
/// only reports which assertion tripped without saying which guarantee broke.
fn merge_polluted_user_prompt_submit_hooks() -> Vec<String> {
    let temp_dir = TempDir::new().unwrap();
    // A stale loom hook is recognised under the resolved home only.
    let home = TempDir::new().unwrap();
    let _env = crate::assets::install::test_env::InstallRootsEnv::isolate(home.path());
    let stale = format!(
        "{}/.claude/hooks/loom/skill-trigger.sh",
        home.path().display()
    );
    let stale = stale.as_str();
    let repo_root = temp_dir.path();
    let hooks_dir = temp_dir.path().join("hooks");
    let claude_dir = repo_root.join(".claude");
    std::fs::create_dir_all(&claude_dir).unwrap();

    let existing = json!({
        "hooks": {
            "UserPromptSubmit": [
                {"matcher": "*", "hooks": [{"type": "command", "command": stale}]},
                {"matcher": "*", "hooks": [{"type": "command", "command": stale}]},
                {"matcher": "*", "hooks": [{"type": "command", "command": FOREIGN_COMMAND}]},
            ]
        }
    });
    std::fs::write(
        claude_dir.join("settings.local.json"),
        serde_json::to_string_pretty(&existing).unwrap(),
    )
    .unwrap();

    ensure_loom_permissions_to(repo_root, Some(&hooks_dir)).unwrap();

    let content = std::fs::read_to_string(claude_dir.join("settings.local.json")).unwrap();
    let settings: Value = serde_json::from_str(&content).unwrap();
    settings["hooks"]["UserPromptSubmit"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["hooks"][0]["command"].as_str().unwrap().to_string())
        .collect()
}

/// Duplicate loom `UserPromptSubmit` entries must collapse to exactly one of
/// each of loom's current hooks — not accumulate across `loom init` reruns.
#[test]
#[serial_test::serial]
fn user_prompt_submit_merge_collapses_duplicates() {
    let commands = merge_polluted_user_prompt_submit_hooks();

    assert_eq!(
        commands
            .iter()
            .filter(|c| c.ends_with("skill-trigger.sh"))
            .count(),
        1,
        "duplicate loom entries were not collapsed: {commands:?}"
    );
    assert_eq!(
        commands
            .iter()
            .filter(|c| c.ends_with("user-prompt-context.sh"))
            .count(),
        1,
        "the new loom hook was not added: {commands:?}"
    );
}

/// A FOREIGN (non-loom-path) `UserPromptSubmit` entry must survive the
/// remove-all-loom-then-reappend merge untouched.
#[test]
#[serial_test::serial]
fn user_prompt_submit_merge_preserves_foreign_entry() {
    let commands = merge_polluted_user_prompt_submit_hooks();

    assert!(
        commands.iter().any(|c| c == FOREIGN_COMMAND),
        "foreign UserPromptSubmit entry was dropped by the loom merge: {commands:?}"
    );
    assert_eq!(
        commands.len(),
        3,
        "expected 2 loom entries + 1 preserved foreign entry: {commands:?}"
    );
}
