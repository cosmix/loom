//! Unit tests for `session_settings/contents.rs`: the capsule document each
//! session kind launches under.

use super::contents::{capsule_settings, CapsuleInputs};
use crate::hooks::HookEvent;
use crate::models::session::SessionType;
use crate::models::stage::{Implementer, Implementers, Stage, StageType};
use crate::plan::schema::PermissionMode;
use crate::sandbox::control_surfaces::{session_denies, DenyInputs, SessionDenies};
use crate::sandbox::MergedSandboxConfig;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const ALL_KINDS: [SessionType; 5] = [
    SessionType::Stage,
    SessionType::Contract,
    SessionType::Knowledge,
    SessionType::Merge,
    SessionType::Adjudication,
];

pub(super) const HOOKS_DIR: &str = "/home/op/.claude/hooks/loom";
/// The accepted loom binary every capsule's guard registrations run.
pub(super) const LOOM_BIN: &str = "/opt/loom/bin/loom";

/// The codex lane's `~/.claude/plugins` entries, as `codex_plugin_entries` lists them.
const PLUGIN_ENTRIES: [&str; 2] = [
    ".claude/plugins/cache/**",
    ".claude/plugins/installed_plugins.json",
];

pub(super) fn sandbox(codex: bool) -> MergedSandboxConfig {
    let lanes = if codex {
        vec![Implementer::Claude, Implementer::Codex]
    } else {
        vec![Implementer::Claude]
    };
    crate::sandbox::merge_config(
        &Default::default(),
        &Stage::default().sandbox,
        StageType::Standard,
        &Implementers::new(lanes),
    )
}

/// The write denies of a session in `/repo/.worktrees/s1` or the checkout.
pub(super) fn denies(worktree_rooted: bool, codex: bool) -> SessionDenies {
    let entries: Vec<String> = PLUGIN_ENTRIES.iter().map(|e| e.to_string()).collect();
    session_denies(&DenyInputs {
        repo_root: Path::new("/repo"),
        state_root: Path::new("/repo/.loom/work"),
        worktree: worktree_rooted.then_some(Path::new("/repo/.worktrees/s1")),
        executable_dirs: &[PathBuf::from(HOOKS_DIR)],
        plugin_entries: codex.then_some(entries.as_slice()),
        writable_roots: &[],
    })
    .unwrap()
}

fn try_build(
    kind: SessionType,
    config: &MergedSandboxConfig,
    approved: &[String],
    checkout: Option<&Value>,
    worktree_rooted: bool,
) -> anyhow::Result<Value> {
    let denies = denies(worktree_rooted, config.implementers.includes_codex());
    // `/repo/.loom/work` holds no config, so the user tier picks the lane: the
    // legacy lane these tests pin, over the native default.
    let user = tempfile::NamedTempFile::new()?;
    std::fs::write(user.path(), "[codex]\nbackend = \"legacy\"\n")?;
    let _legacy = crate::user_config::redirect_user_config(user.path().to_path_buf());
    capsule_settings(&CapsuleInputs {
        kind,
        sandbox: config,
        worktree_rooted,
        cwd: Path::new(if worktree_rooted {
            "/repo/.worktrees/s1"
        } else {
            "/repo"
        }),
        state_root: Path::new("/repo/.loom/work"),
        repo_root: Path::new("/repo"),
        hooks_dir: Path::new(HOOKS_DIR),
        loom_bin: Path::new(LOOM_BIN),
        scratch_dir: Path::new("/scratch/session-1"),
        approved,
        checkout_settings: checkout,
        denies: &denies,
        python3: None,
        python_hooks: &[],
        hidden_sockets: &[],
        workflow_licensed: false,
    })
}

pub(super) fn build(
    kind: SessionType,
    config: &MergedSandboxConfig,
    approved: &[String],
    checkout: Option<&Value>,
    worktree_rooted: bool,
) -> Value {
    try_build(kind, config, approved, checkout, worktree_rooted).unwrap()
}

/// The capsule for `kind` from where it runs, with nothing approved.
fn plain(kind: SessionType) -> Value {
    build(kind, &sandbox(false), &[], None, kind == SessionType::Stage)
}

/// Every kind's capsule from both locations, with and without the codex lane.
fn every_capsule() -> Vec<(String, Value)> {
    let mut capsules = Vec::new();
    for kind in ALL_KINDS {
        for worktree_rooted in [true, false] {
            for codex in [false, true] {
                let label = format!("{kind} worktree={worktree_rooted} codex={codex}");
                let settings = build(kind, &sandbox(codex), &[], None, worktree_rooted);
                capsules.push((label, settings));
            }
        }
    }
    capsules
}

pub(super) fn strings(settings: &Value, pointer: &str) -> Vec<String> {
    settings
        .pointer(pointer)
        .and_then(Value::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn assert_has(settings: &Value, pointer: &str, expected: &str, context: impl std::fmt::Display) {
    let entries = strings(settings, pointer);
    assert!(
        entries.iter().any(|entry| entry == expected),
        "{context}: missing {expected}: {entries:?}"
    );
}

/// Every `(event, matcher, command)` the capsule registers.
pub(super) fn hooks(settings: &Value) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for (event, entries) in settings["hooks"].as_object().expect("a hooks block") {
        for entry in entries.as_array().expect("an event array") {
            let matcher = entry["matcher"].as_str().unwrap_or_default().to_string();
            for hook in entry["hooks"].as_array().expect("a hook list") {
                let command = hook["command"].as_str().unwrap_or_default().to_string();
                found.push((event.clone(), matcher.clone(), command));
            }
        }
    }
    found
}

fn registers(settings: &Value, event: &str, script: &str) -> bool {
    let suffix = format!("/{script}");
    hooks(settings)
        .iter()
        .any(|(registered, _, command)| registered == event && command.ends_with(&suffix))
}

/// The command a capsule registers for the built-in guard `name`.
fn guard_command(name: &str) -> String {
    format!("{LOOM_BIN} hook run {name}")
}

fn registers_guard(settings: &Value, event: &str, name: &str) -> bool {
    let expected = guard_command(name);
    hooks(settings)
        .iter()
        .any(|(registered, _, command)| registered == event && *command == expected)
}

#[test]
fn every_kind_gets_the_sandbox_and_the_scratch_grant_in_both_layers() {
    for kind in ALL_KINDS {
        let settings = plain(kind);
        assert_eq!(settings["sandbox"]["enabled"], json!(true), "{kind}");
        assert_has(
            &settings,
            "/sandbox/filesystem/allowWrite",
            "/scratch/session-1",
            kind,
        );
        assert_has(
            &settings,
            "/permissions/allow",
            "Edit(//scratch/session-1/**)",
            kind,
        );
        assert_eq!(settings["worktree"]["bgIsolation"], json!("none"), "{kind}");
        assert_eq!(
            settings["permissions"]["defaultMode"],
            json!("auto"),
            "{kind}"
        );
        assert_eq!(settings["hasTrustDialogAccepted"], json!(true), "{kind}");
        assert!(
            settings.get("env").is_none(),
            "{kind} must carry no env block: {settings}"
        );
    }
}

#[test]
fn every_kind_registers_the_relay_hook_and_runs_every_hook_under_bin_bash() {
    let relay = format!("/bin/bash {HOOKS_DIR}/loom-relay.sh");
    for kind in ALL_KINDS {
        let registered = hooks(&plain(kind));
        assert!(
            registered.iter().any(|(event, matcher, command)| {
                event == "PostToolUse" && matcher == "Bash" && *command == relay
            }),
            "{kind}: {registered:?}"
        );
        let guard_prefix = guard_command("");
        for (_, _, command) in &registered {
            let guard = command.starts_with(&guard_prefix);
            assert!(
                guard || command.starts_with("/bin/bash /"),
                "{kind}: {command}"
            );
        }
    }
}

/// The global hook table reaches every capsule through `guard_hooks_config`; a
/// second registration in the capsule would run the guard or the hook twice.
#[test]
fn every_kind_registers_the_relay_guard_and_stop_hook_exactly_once() {
    for kind in ALL_KINDS {
        let registered = hooks(&plain(kind));
        for (event, tail) in [
            ("PreToolUse", guard_command("loom-relay-guard")),
            ("Stop", "/loom-relay-stop.sh".to_string()),
        ] {
            let count = registered
                .iter()
                .filter(|(e, _, command)| e == event && command.ends_with(&tail))
                .count();
            assert_eq!(count, 1, "{kind}: {event} {tail}");
        }
    }
}

#[test]
fn stage_and_knowledge_get_every_session_hook_and_the_completion_pin() {
    for kind in [
        SessionType::Stage,
        SessionType::Contract,
        SessionType::Knowledge,
    ] {
        let settings = plain(kind);
        for (event, script) in [
            ("SessionStart", "session-start.sh"),
            ("PostToolUse", "post-tool-use.sh"),
            ("PreCompact", "pre-compact.sh"),
            ("SessionEnd", "session-end.sh"),
            ("Stop", "learning-validator.sh"),
            ("SubagentStart", "subagent-start.sh"),
            ("SubagentStop", "subagent-stop.sh"),
        ] {
            assert!(
                registers(&settings, event, script),
                "{kind} must register {script} on {event}"
            );
        }
        for name in ["loom-control-complete", "commit-filter"] {
            assert!(
                registers_guard(&settings, "PreToolUse", name),
                "{kind} must register the {name} guard on PreToolUse"
            );
        }
        assert!(
            !registers_guard(&settings, "PostToolUse", "loom-control-complete"),
            "{kind} must not register the completion pin on PostToolUse"
        );
    }
}

/// Spelled out from the event's script name so the emitter cannot vouch for itself.
#[test]
fn a_stage_capsule_registers_every_session_event_under_bin_bash() {
    let registered = hooks(&plain(SessionType::Stage));

    for event in HookEvent::all() {
        let name = event.to_string();
        let command = format!("/bin/bash {HOOKS_DIR}/{}", event.script_name());
        assert!(
            registered
                .iter()
                .any(|(registered_event, matcher, script)| {
                    registered_event == &name && matcher == "*" && script == &command
                }),
            "{name} {command} missing from the production capsule"
        );
    }
}

#[test]
fn merge_and_adjudication_get_only_the_heartbeat_and_the_guards() {
    for kind in [SessionType::Merge, SessionType::Adjudication] {
        let settings = plain(kind);
        for (present, event, script) in [
            (true, "PostToolUse", "post-tool-use.sh"),
            (false, "SessionStart", "session-start.sh"),
            (false, "PreCompact", "pre-compact.sh"),
        ] {
            let registered = registers(&settings, event, script);
            assert_eq!(registered, present, "{kind} {script}");
        }
        assert!(
            registers_guard(&settings, "PreToolUse", "commit-filter"),
            "{kind} must register the commit-filter guard"
        );
        assert!(
            !hooks(&settings)
                .iter()
                .any(|(_, _, command)| command.ends_with(" hook run loom-control-complete")),
            "{kind} must not register the completion pin"
        );
    }
}

#[test]
fn the_state_root_grants_are_resolved_and_the_tokens_denied() {
    let settings = plain(SessionType::Stage);
    for (pointer, rule) in [
        ("/permissions/allow", "Read(//repo/.loom/work/config.toml)"),
        ("/permissions/allow", "Read(//repo/.loom/work/signals/**)"),
        ("/permissions/allow", "Read(//repo/.loom/work/handoffs/**)"),
        ("/permissions/allow", "Read(//repo/.loom/work/memory/**)"),
        ("/permissions/allow", "Read(//repo/doc/plans/**)"),
        (
            "/sandbox/filesystem/denyRead",
            "//repo/.loom/work/admin.token",
        ),
        (
            "/sandbox/filesystem/denyRead",
            "//repo/.loom/work/completion-attestation.key",
        ),
    ] {
        assert_has(&settings, pointer, rule, "state root");
    }
}

#[test]
fn every_capsule_hides_the_saved_terminal_histories() {
    for (label, settings) in every_capsule() {
        assert_has(
            &settings,
            "/sandbox/filesystem/denyRead",
            "//repo/.loom/work/terminal-history",
            &label,
        );
    }
}

#[test]
fn no_capsule_grants_a_handoff_edit_in_any_spelling() {
    for (label, settings) in every_capsule() {
        let allow = strings(&settings, "/permissions/allow");
        assert!(
            !allow
                .iter()
                .any(|rule| rule.starts_with("Edit(") && rule.contains("handoffs")),
            "{label}: {allow:?}"
        );
    }
}

/// Plan section 10's shape: a literal path, or a literal directory followed
/// by `/**`; no other glob character and no `..` anywhere.
fn literal_shape(path: &str) -> bool {
    let literal = path.strip_suffix("/**").unwrap_or(path);
    !literal.is_empty()
        && !literal.contains(['*', '?', '[', '{'])
        && !literal.split('/').any(|part| part == "..")
}

#[test]
fn every_generated_path_rule_and_sandbox_path_has_the_literal_shape() {
    for (label, settings) in every_capsule() {
        for pointer in ["/permissions/allow", "/permissions/deny"] {
            for rule in strings(&settings, pointer) {
                let Some((tool, rest)) = rule.split_once('(') else {
                    continue;
                };
                if !["Edit", "Read", "Write", "MultiEdit"].contains(&tool) {
                    continue;
                }
                let path = rest.strip_suffix(')').expect("a closed rule");
                let spelled = !path.starts_with('/') || path.starts_with("//");
                assert!(spelled && literal_shape(path), "{label}: {rule}");
                let read_deny = tool == "Read" && pointer.ends_with("deny");
                assert!(!read_deny, "{label}: a Read deny {rule}");
            }
        }
        for list in ["allowWrite", "denyWrite", "denyRead"] {
            for path in strings(&settings, &format!("/sandbox/filesystem/{list}")) {
                // The write denies are exact literals, never a pattern.
                let pattern = list == "denyWrite" && path.contains('*');
                assert!(literal_shape(&path) && !pattern, "{label}: {list} {path}");
            }
        }
    }
}

#[path = "tests_capsule_contents_config.rs"]
mod config;
