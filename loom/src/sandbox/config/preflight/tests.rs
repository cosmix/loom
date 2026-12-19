//! Each refusal of the sandbox preflight with a failing input and a passing
//! control, over injected host facts and temporary directories only.

use super::local_settings::strip_loom_written_keys;
use super::*;
use crate::fs::permissions::install_loom_hooks_to;
use serde_json::{json, Value};
use std::os::unix::fs::{symlink, PermissionsExt};
use tempfile::TempDir;

/// A host whose every fact passes: this build's hooks and a loom binary in
/// `temp`, and one writable root beside them.
fn clean_host(temp: &TempDir) -> HostFacts {
    let hooks_dir = temp.path().join("hooks");
    install_loom_hooks_to(&hooks_dir).unwrap();
    let loom_bin = temp.path().join("loom");
    std::fs::write(&loom_bin, "").unwrap();
    let writable = temp.path().join("writable");
    std::fs::create_dir_all(&writable).unwrap();
    HostFacts {
        writable_roots: vec![writable],
        hooks_dir: Some(hooks_dir),
        loom_bin,
        hook_path: Vec::new(),
        python3: None,
        python_hooks: Vec::new(),
    }
}

fn executable(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn stage(id: &str, sandbox: StageSandboxConfig) -> Stage {
    Stage {
        id: id.to_string(),
        sandbox,
        ..Stage::default()
    }
}

#[test]
fn check_1_refuses_a_disabled_or_escapable_sandbox_and_names_where_it_was_set() {
    let plan = SandboxConfig::default();
    let clean = stage("clean", StageSandboxConfig::default());
    assert!(sandbox_policy_refusals(&plan, std::slice::from_ref(&clean)).is_empty());

    let off = StageSandboxConfig {
        enabled: Some(false),
        ..StageSandboxConfig::default()
    };
    let out = StageSandboxConfig {
        allow_unsandboxed_escape: Some(true),
        ..StageSandboxConfig::default()
    };
    let stages = [clean.clone(), stage("off", off), stage("out", out)];
    let refusals = sandbox_policy_refusals(&plan, &stages);
    assert_eq!(refusals.len(), 2, "{refusals:?}");
    for (refusal, start) in refusals.iter().zip([
        "stage `off`: sandbox.enabled=false",
        "stage `out`: sandbox.allow_unsandboxed_escape=true",
    ]) {
        assert!(refusal.starts_with(start), "{refusal}");
        assert!(
            refusal.ends_with("(set by the stage's own `sandbox:` override)"),
            "{refusal}"
        );
    }

    let plan = SandboxConfig {
        enabled: false,
        ..SandboxConfig::default()
    };
    let refusals = sandbox_policy_refusals(&plan, &[clean]);
    assert!(
        refusals[0].ends_with("(set by the plan's `sandbox:` block)"),
        "{refusals:?}"
    );
}

#[test]
fn check_2_refuses_a_missing_hooks_dir_or_a_drifted_hook_script() {
    let temp = TempDir::new().unwrap();
    let mut facts = clean_host(&temp);
    assert_eq!(host_refusals(&facts), Vec::<String>::new());

    std::fs::write(
        temp.path().join("hooks").join("loom-relay.sh"),
        "#!/bin/bash\n",
    )
    .unwrap();
    let refusals = host_refusals(&facts);
    assert!(
        refusals.len() == 1 && refusals[0].contains("loom-relay.sh"),
        "{refusals:?}"
    );

    facts.hooks_dir = None;
    let refusals = host_refusals(&facts);
    let missing = "no verified loom hooks directory";
    assert!(
        refusals.len() == 1 && refusals[0].starts_with(missing),
        "{refusals:?}"
    );
}

#[test]
fn check_3_refuses_loom_bin_or_the_hooks_dir_resolving_under_a_writable_root() {
    let temp = TempDir::new().unwrap();
    let mut facts = clean_host(&temp);
    assert_eq!(host_refusals(&facts), Vec::<String>::new());
    let planted = facts.writable_roots[0].join("loom");
    std::fs::write(&planted, "").unwrap();
    // Outside every root by name; the link resolves into one.
    let link = temp.path().join("loom-link");
    symlink(&planted, &link).unwrap();
    facts.loom_bin = link;
    let refusals = host_refusals(&facts);
    assert!(
        refusals.len() == 1 && refusals[0].starts_with("LOOM_BIN"),
        "{refusals:?}"
    );

    let other = TempDir::new().unwrap();
    let mut facts = clean_host(&other);
    facts.writable_roots.push(other.path().join("hooks"));
    let refusals = host_refusals(&facts);
    let hooks = "the loom hooks directory";
    assert!(
        refusals.len() == 1 && refusals[0].starts_with(hooks),
        "{refusals:?}"
    );
}

#[test]
fn python_hook_scripts_finds_only_the_files_shebanged_for_python() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path();
    std::fs::write(dir.join("py.sh"), "#!/usr/bin/env python3\nprint('hi')\n").unwrap();
    std::fs::write(dir.join("run.sh"), "#!/usr/bin/env bash\necho hi\n").unwrap();
    std::fs::write(dir.join("no-shebang"), "echo hi\n").unwrap();
    assert_eq!(python_hook_scripts(Some(dir)), vec![dir.join("py.sh")]);
    assert_eq!(python_hook_scripts(None), Vec::<PathBuf>::new());
}

#[test]
fn check_4_refuses_a_hook_tool_that_resolves_under_a_writable_root() {
    let temp = TempDir::new().unwrap();
    let mut facts = clean_host(&temp);
    let bin = temp.path().join("bin");
    executable(&bin.join("jq"));
    facts.hook_path = vec![bin.clone()];
    assert_eq!(host_refusals(&facts), Vec::<String>::new());

    let planted = facts.writable_roots[0].join("jq");
    executable(&planted);
    std::fs::remove_file(bin.join("jq")).unwrap();
    symlink(&planted, bin.join("jq")).unwrap();
    let refusals = host_refusals(&facts);
    assert!(
        refusals.len() == 1 && refusals[0].starts_with("hook tool `jq`"),
        "{refusals:?}"
    );
}

/// Every key section 12 lists loom as writing into the main repo's
/// `.claude/settings.local.json`, in the shapes the main-repo and
/// knowledge-stage writers left them.
const LOOM_WRITTEN_KEYS: [&str; 12] = [
    "Read(.loom/work/config.toml)",
    "Read(.loom/work/signals/**)",
    "Read(../.loom/work/memory/**)",
    "Read(//repo/.loom/work/handoffs/**)",
    "Read(//home/you/src/*/.loom/work/disputes/**)",
    "Edit(.loom/work/handoffs/**)",
    "Edit(//repo/.loom/work/handoffs/**)",
    "Write(.loom/work/handoffs/**)",
    "Read(//repo/doc/plans/**)",
    "Edit(loom/target)",
    "Edit(//srv/out)",
    "Edit(~/.cargo/registry)",
];

/// Rules an operator approved, which `strip_loom_written_keys` must leave
/// alone.
const KEPT_KEYS: [&str; 4] = [
    "Bash(cargo test:*)",
    "Edit(src/**)",
    "Edit(../escape)",
    "Read(//repo/doc/other/**)",
];

/// Historical session registrations merged into the global guard fixture,
/// minus the events the global table registers itself (a current registration,
/// which the strip keeps).
fn session_hooks_settings() -> Value {
    let session = crate::hooks::tests::session_hook_fixture(Path::new("/hooks"));
    // The real table: the strip keeps a global registration only in its canonical spelling.
    let mut hooks = crate::fs::permissions::loom_hooks_config().unwrap();
    for (event, rules) in session.as_object().unwrap() {
        if event == "SubagentStart" {
            continue;
        }
        let slot = hooks
            .as_object_mut()
            .unwrap()
            .entry(event.clone())
            .or_insert_with(|| json!([]));
        slot.as_array_mut()
            .unwrap()
            .extend(rules.as_array().unwrap().iter().cloned());
    }
    hooks
}

#[test]
fn the_loom_written_keys_are_exactly_section_12s_list() {
    let hooks = session_hooks_settings();
    let allow: Vec<&str> = LOOM_WRITTEN_KEYS
        .iter()
        .chain(&KEPT_KEYS)
        .copied()
        .collect();
    let allow_write = ["loom/target", "/srv/out", "~/.cargo/registry", "../escape"];
    let mut settings = json!({
        "sandbox": { "enabled": true, "filesystem": { "allowWrite": allow_write } },
        "permissions": { "defaultMode": "auto", "allow": allow },
        "hooks": hooks,
        "env": { "LOOM_WORK_DIR": "/repo/.loom/work", "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1" },
        "worktree": { "bgIsolation": "none" }
    });

    let removed = strip_loom_written_keys(&mut settings, Path::new("/repo"));

    assert_eq!(removed.allow_rules, LOOM_WRITTEN_KEYS);
    assert_eq!(
        removed.session_hooks.len(),
        crate::hooks::HookEvent::all().len() - 1,
        "{:?}",
        removed.session_hooks
    );
    assert_eq!(
        removed.summary(),
        format!(
            "sandbox block, 12 permission rule(s), {} session hook registration(s), env.LOOM_WORK_DIR",
            crate::hooks::HookEvent::all().len() - 1
        )
    );
    let expected: Value = json!({
        "permissions": { "defaultMode": "auto", "allow": KEPT_KEYS },
        "hooks": crate::fs::permissions::loom_hooks_config().unwrap(),
        "env": { "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1" },
        "worktree": { "bgIsolation": "none" }
    });
    assert_eq!(settings, expected);
    assert!(strip_loom_written_keys(&mut settings, Path::new("/repo")).is_empty());
}

/// `settings.local.json` as `configure_loom_hooks` writes it.
fn write_configured_settings(repo: &Path) {
    let mut settings = serde_json::Map::new();
    crate::fs::permissions::configure_loom_hooks(&mut settings).unwrap();
    let path = repo.join(".claude/settings.local.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_string(&settings).unwrap()).unwrap();
}

#[test]
fn the_global_tables_registrations_are_not_loom_written_keys() {
    let repo = TempDir::new().unwrap();
    write_configured_settings(repo.path());

    let keys = settings_local_loom_keys(repo.path());

    assert!(keys.is_empty(), "{keys:?}");
    // The SubagentStart entry is really there, so the assertion above is not vacuous.
    let text = std::fs::read_to_string(repo.path().join(".claude/settings.local.json")).unwrap();
    assert!(text.contains("subagent-start.sh"), "{text}");
}

#[test]
fn a_differently_spelled_duplicate_of_a_global_registration_is_stripped() {
    let repo = TempDir::new().unwrap();
    write_configured_settings(repo.path());
    let path = repo.path().join(".claude/settings.local.json");
    let mut settings: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let canonical = settings["hooks"]["SubagentStart"][0].clone();
    settings["hooks"]["SubagentStart"] = json!([canonical.clone(), {
        "matcher": "*",
        "hooks": [{ "type": "command", "command": "$HOME/.claude/hooks/loom/subagent-start.sh" }]
    }]);
    std::fs::write(&path, serde_json::to_string(&settings).unwrap()).unwrap();

    let keys = settings_local_loom_keys(repo.path());
    assert_eq!(keys.session_hooks, ["SubagentStart:subagent-start.sh"]);

    let removed = strip_loom_written_keys(&mut settings, repo.path());
    assert_eq!(removed.session_hooks, ["SubagentStart:subagent-start.sh"]);
    assert_eq!(settings["hooks"]["SubagentStart"], json!([canonical]));
}

#[test]
fn a_duplicate_spelling_inside_the_canonical_entry_is_removed_and_the_canonical_command_kept() {
    let repo = TempDir::new().unwrap();
    write_configured_settings(repo.path());
    let path = repo.path().join(".claude/settings.local.json");
    let mut settings: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let canonical = settings["hooks"]["SubagentStart"][0].clone();
    let mut mixed = canonical.clone();
    mixed["hooks"].as_array_mut().unwrap().push(
        json!({ "type": "command", "command": "$HOME/.claude/hooks/loom/subagent-start.sh" }),
    );
    settings["hooks"]["SubagentStart"] = json!([mixed]);

    let removed = strip_loom_written_keys(&mut settings, repo.path());

    assert_eq!(removed.session_hooks, ["SubagentStart:subagent-start.sh"]);
    assert_eq!(settings["hooks"]["SubagentStart"], json!([canonical]));
}

#[test]
fn an_entry_with_a_handler_that_is_not_a_command_is_kept_whole_and_not_reported() {
    let repo = TempDir::new().unwrap();
    write_configured_settings(repo.path());
    let path = repo.path().join(".claude/settings.local.json");
    let mut settings: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let canonical = settings["hooks"]["SubagentStart"][0]["hooks"][0].clone();
    let mixed = json!([
        { "matcher": "*", "hooks": [canonical.clone(), { "type": "prompt", "prompt": "mine" }] },
        { "matcher": "*", "hooks": [canonical, { "command": 5 }] }
    ]);
    settings["hooks"]["SubagentStart"] = mixed.clone();

    let removed = strip_loom_written_keys(&mut settings, repo.path());

    assert!(
        removed.session_hooks.is_empty(),
        "{:?}",
        removed.session_hooks
    );
    assert_eq!(settings["hooks"]["SubagentStart"], mixed);
}

#[test]
fn a_quoted_canonical_command_is_recognised_and_its_duplicate_spelling_removed() {
    let script = "subagent-start.sh";
    let quoted = "'/home/a b/.claude/hooks/loom/subagent-start.sh'";
    let entry = json!({ "matcher": "*", "hooks": [
        { "type": "command", "command": quoted },
        { "type": "command", "command": "$HOME/.claude/hooks/loom/subagent-start.sh" }
    ]});
    let mut stale = 0;

    let kept = local_settings::keep_entry(entry, script, Some(quoted), &mut stale).unwrap();

    assert_eq!(stale, 1);
    assert_eq!(
        kept,
        json!({ "matcher": "*", "hooks": [{ "type": "command", "command": quoted }] })
    );
}

#[test]
fn a_stale_registration_of_an_event_the_global_table_lacks_is_still_stripped() {
    let repo = TempDir::new().unwrap();
    write_configured_settings(repo.path());
    let path = repo.path().join(".claude/settings.local.json");
    let mut settings: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    settings["hooks"]["PreCompact"] = json!([{
        "matcher": "*",
        "hooks": [{ "type": "command", "command": "/hooks/pre-compact.sh" }]
    }]);
    std::fs::write(&path, serde_json::to_string(&settings).unwrap()).unwrap();

    let keys = settings_local_loom_keys(repo.path());

    assert_eq!(keys.session_hooks, ["PreCompact:pre-compact.sh"]);
}
