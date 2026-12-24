//! The self-check a planning session's settings pass before they are written.
//!
//! It mirrors the refusals of `sandbox::config::validate_config` (`sandbox/config.rs:155-175`)
//! on the emitted JSON, since a planning session has no `MergedSandboxConfig`, and adds the
//! planning-specific ones of section 12. Each refusal names the key it found wrong.

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::permissions::{permission_mode, tool_denies, ASK_USER_QUESTION};
use super::{PRE_TOOL_USE, PRE_TOOL_USE_MATCHER};
use crate::plan_session::kind::SessionKind;
use crate::process::sign_in::credential_denies;

/// `sandbox.network` keys that open a way out of the sandbox.
const NETWORK_ESCAPES: [&str; 4] = [
    "allowedDomains",
    "allowLocalBinding",
    "allowUnixSockets",
    "allowAllUnixSockets",
];

const MODE_POINTER: &str = "/permissions/defaultMode";

/// Refuse `settings` unless every planning invariant holds for a session of `kind`:
/// `/permissions/defaultMode` equal to `permission_mode(kind)`, then the checks of
/// [`assert_planning_settings`]. `sandbox` is the configured `plan.sandbox`.
pub fn assert_planning_settings_for(
    settings: &Value,
    kind: &SessionKind,
    sandbox: bool,
) -> Result<()> {
    let wanted = permission_mode(kind);
    if settings.pointer(MODE_POINTER) != Some(&json!(wanted)) {
        bail!("planning settings: {MODE_POINTER} must be \"{wanted}\" for this session kind");
    }
    check_shared(settings, sandbox)
}

/// Refuse `settings` unless every planning invariant holds: a permission mode of `"auto"` or
/// `"default"` (never `acceptEdits`, `bypassPermissions` or anything else; callers that know
/// the session kind use `assert_planning_settings_for`), the bypass lock, the sandbox state
/// `sandbox` names (`plan.sandbox`): with it on the sandbox switches, the sign-in variable
/// denies and no network escape, with
/// it off `/sandbox/enabled` equal to `false`, no `Write(` rule and no `Read(` deny, every required tool deny
/// plus `AskUserQuestion`, no background worktree isolation, and the guard's `PreToolUse` hook.
/// Peer-tool denies are optional for pressure sessions (inferred from their
/// `Bash(touch -- <marker>)` allow) and sessions with `teammateMode` set to `"in-process"`.
pub fn assert_planning_settings(settings: &Value, sandbox: bool) -> Result<()> {
    let mode = settings.pointer(MODE_POINTER).and_then(Value::as_str);
    if !matches!(mode, Some("auto" | "default")) {
        let found = settings
            .pointer(MODE_POINTER)
            .map_or_else(|| "nothing".to_owned(), Value::to_string);
        bail!("planning settings: {MODE_POINTER} must be \"auto\" or \"default\", found {found}");
    }
    check_shared(settings, sandbox)
}

/// The sandbox pairs of the state `sandbox` names. Layer 1 off emits `enabled: false` alone;
/// no other state is accepted, so a settings object never differs from the configured one.
fn sandbox_pairs(sandbox: bool) -> Vec<(&'static str, Value)> {
    if sandbox {
        vec![
            ("/sandbox/enabled", json!(true)),
            ("/sandbox/failIfUnavailable", json!(true)),
            ("/sandbox/allowUnsandboxedCommands", json!(false)),
            ("/sandbox/autoAllowBashIfSandboxed", json!(false)),
            ("/sandbox/credentials", credential_denies()),
        ]
    } else {
        vec![("/sandbox/enabled", json!(false))]
    }
}

/// Every invariant that does not depend on the permission mode.
fn check_shared(settings: &Value, sandbox: bool) -> Result<()> {
    let expected = [
        (
            "/permissions/disableBypassPermissionsMode",
            json!("disable"),
        ),
        ("/worktree/bgIsolation", json!("none")),
    ]
    .into_iter()
    .chain(sandbox_pairs(sandbox));
    for (pointer, wanted) in expected {
        let found = settings.pointer(pointer);
        if found != Some(&wanted) {
            let found = found.map_or_else(|| "nothing".to_owned(), Value::to_string);
            bail!("planning settings: {pointer} must be {wanted}, found {found}");
        }
    }
    if sandbox {
        check_network(settings)?;
    }
    check_rules(settings)?;
    check_guard_hook(settings)
}

/// No `sandbox.network` key that opens a way out of the sandbox.
fn check_network(settings: &Value) -> Result<()> {
    for key in NETWORK_ESCAPES {
        if settings
            .pointer(&format!("/sandbox/network/{key}"))
            .is_some()
        {
            bail!("planning settings: /sandbox/network/{key} must be absent");
        }
    }
    Ok(())
}

/// No `Write(` rule anywhere, no `Read(` deny, and every required deny present. Peer-tool
/// denies are required unless a `Bash(touch -- <marker>)` allow identifies a pressure session or
/// `teammateMode` is `"in-process"`.
fn check_rules(settings: &Value) -> Result<()> {
    let allow = strings(settings, "/permissions/allow")?;
    let ask = strings(settings, "/permissions/ask")?;
    let deny = strings(settings, "/permissions/deny")?;
    let lists = [("allow", &allow), ("ask", &ask), ("deny", &deny)];
    for (section, list) in lists {
        if let Some(rule) = list.iter().find(|rule| rule.starts_with("Write(")) {
            bail!("planning settings: /permissions/{section} holds the inert rule {rule}");
        }
    }
    if let Some(rule) = deny.iter().find(|rule| rule.starts_with("Read(")) {
        bail!("planning settings: /permissions/deny holds the read deny {rule}");
    }
    let pressure = allow.iter().any(|rule| rule.starts_with("Bash(touch "));
    let peer_tools =
        pressure || settings.get("teammateMode").and_then(Value::as_str) == Some("in-process");
    let required = tool_denies(!peer_tools)
        .into_iter()
        .chain([ASK_USER_QUESTION]);
    for tool in required {
        if !deny.contains(&tool) {
            bail!("planning settings: /permissions/deny lacks {tool}");
        }
    }
    Ok(())
}

/// A `PreToolUse` entry with the guard's matcher running `loom plan hook PreToolUse`.
fn check_guard_hook(settings: &Value) -> Result<()> {
    let pointer = format!("/hooks/{PRE_TOOL_USE}");
    let entries = settings.pointer(&pointer).and_then(Value::as_array);
    let runs_guard = |hook: &Value| {
        hook["type"] == "command"
            && hook["command"]
                .as_str()
                .is_some_and(|command| command.contains(" plan hook PreToolUse "))
    };
    let present = entries.into_iter().flatten().any(|entry| {
        entry["matcher"] == PRE_TOOL_USE_MATCHER
            && entry["hooks"]
                .as_array()
                .is_some_and(|hooks| hooks.iter().any(runs_guard))
    });
    if !present {
        bail!("planning settings: {pointer} lacks the planning guard hook");
    }
    Ok(())
}

/// The strings of the array at `pointer`; anything else there is refused.
fn strings<'v>(settings: &'v Value, pointer: &str) -> Result<Vec<&'v str>> {
    let Some(items) = settings.pointer(pointer).and_then(Value::as_array) else {
        bail!("planning settings: {pointer} must be a list");
    };
    let mut list = Vec::with_capacity(items.len());
    for item in items {
        let Some(text) = item.as_str() else {
            bail!("planning settings: {pointer} holds a non-string entry {item}");
        };
        list.push(text);
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Value {
        json!({
            "sandbox": {
                "enabled": true, "failIfUnavailable": true,
                "autoAllowBashIfSandboxed": false, "allowUnsandboxedCommands": false,
                "network": { "strictAllowlist": true },
                "credentials": credential_denies(),
            },
            "permissions": {
                "defaultMode": "default", "disableBypassPermissionsMode": "disable",
                "allow": ["Edit(//p/doc/product/**)"], "ask": ["WebFetch"],
                "deny": ["LSP", "RemoteTrigger", "CronCreate", "PushNotification", "Monitor",
                         "PowerShell", "Workflow",
                         "SendMessage", "ListAgents", "AskUserQuestion"],
            },
            "worktree": { "bgIsolation": "none" },
            "hooks": { "PreToolUse": [{ "matcher": PRE_TOOL_USE_MATCHER, "hooks": [
                { "type": "command", "command": "/bin/loom plan hook PreToolUse --session-dir /s",
                  "timeout": 10 }] }] },
        })
    }

    fn set(settings: &mut Value, pointer: &str, value: Value) {
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        let object = settings
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap();
        object.insert(key.to_owned(), value);
    }

    /// `settings` must be refused with a message naming `key`.
    fn refused(settings: &Value, key: &str) {
        let error = assert_planning_settings(settings, true)
            .expect_err(key)
            .to_string();
        assert!(error.contains(key), "{key} not named in: {error}");
    }

    #[test]
    fn good_settings_pass() {
        assert_planning_settings(&good(), true).unwrap();
    }

    #[test]
    fn refuses_each_wrong_switch() {
        let cases = [
            ("/permissions/defaultMode", json!("acceptEdits")),
            ("/permissions/disableBypassPermissionsMode", json!("enable")),
            ("/sandbox/enabled", json!(false)),
            ("/sandbox/failIfUnavailable", json!(false)),
            ("/sandbox/allowUnsandboxedCommands", json!(true)),
            ("/sandbox/autoAllowBashIfSandboxed", json!(true)),
            ("/sandbox/credentials", json!({ "envVars": [] })),
            ("/worktree/bgIsolation", json!("worktree")),
        ];
        for (pointer, value) in cases {
            let mut settings = good();
            set(&mut settings, pointer, value);
            refused(&settings, pointer);
        }
    }

    #[test]
    fn mode_must_match_the_session_kind() {
        let pressure = SessionKind::Pressure {
            plan: "doc/plans/PLAN-a.md".into(),
        };
        let cases = [
            (SessionKind::Authoring, "auto", "default"),
            (pressure, "auto", "default"),
            (SessionKind::Summary, "default", "auto"),
            (SessionKind::FindingsSort, "default", "auto"),
        ];
        for (kind, right, wrong) in cases {
            let mut settings = good();
            set(&mut settings, "/permissions/defaultMode", json!(right));
            assert_planning_settings_for(&settings, &kind, true).unwrap();
            assert_planning_settings(&settings, true).unwrap();
            set(&mut settings, "/permissions/defaultMode", json!(wrong));
            let error = assert_planning_settings_for(&settings, &kind, true)
                .expect_err("wrong mode for the kind")
                .to_string();
            assert!(error.contains("/permissions/defaultMode"), "{error}");
            assert_planning_settings(&settings, true).unwrap();
        }
    }

    #[test]
    fn bypass_and_accept_edits_are_refused_for_every_kind() {
        for mode in ["bypassPermissions", "acceptEdits", ""] {
            let mut settings = good();
            set(&mut settings, "/permissions/defaultMode", json!(mode));
            refused(&settings, "/permissions/defaultMode");
            let kind = SessionKind::Authoring;
            assert!(assert_planning_settings_for(&settings, &kind, true).is_err());
        }
    }

    #[test]
    fn refuses_a_missing_switch() {
        let mut settings = good();
        settings["sandbox"]
            .as_object_mut()
            .unwrap()
            .remove("enabled");
        refused(&settings, "/sandbox/enabled");
    }

    #[test]
    fn refuses_each_network_escape() {
        for key in NETWORK_ESCAPES {
            let mut settings = good();
            set(&mut settings, &format!("/sandbox/network/{key}"), json!([]));
            refused(&settings, key);
        }
    }

    #[test]
    fn refuses_write_rules_and_read_denies() {
        for section in ["allow", "ask", "deny"] {
            let mut settings = good();
            let list = settings["permissions"][section].as_array_mut().unwrap();
            list.push(json!("Write(//p/doc/**)"));
            refused(&settings, &format!("/permissions/{section}"));
        }
        let mut settings = good();
        let deny = settings["permissions"]["deny"].as_array_mut().unwrap();
        deny.push(json!("Read(//p/.loom/work/**)"));
        refused(&settings, "Read(//p/.loom/work/**)");
    }

    #[test]
    fn refuses_each_missing_tool_deny() {
        let required = good()["permissions"]["deny"].as_array().unwrap().clone();
        for tool in required.iter().filter_map(Value::as_str) {
            let mut settings = good();
            deny_without(&mut settings, tool);
            refused(&settings, tool);
        }
    }

    #[test]
    fn pressure_settings_keep_the_peer_tools() {
        let mut settings = good();
        let allow = settings["permissions"]["allow"].as_array_mut().unwrap();
        allow.push(json!("Bash(touch -- /s/done/complete)"));
        deny_without(&mut settings, "SendMessage");
        deny_without(&mut settings, "ListAgents");
        assert_planning_settings(&settings, true).unwrap();
        deny_without(&mut settings, "Workflow");
        refused(&settings, "Workflow");
    }

    fn deny_without(settings: &mut Value, tool: &str) {
        let deny = settings["permissions"]["deny"].as_array_mut().unwrap();
        deny.retain(|entry| entry != tool);
    }

    #[test]
    fn refuses_a_missing_or_foreign_guard_hook() {
        let mut settings = good();
        settings["hooks"]
            .as_object_mut()
            .unwrap()
            .remove("PreToolUse");
        refused(&settings, "/hooks/PreToolUse");
        let mut settings = good();
        settings["hooks"]["PreToolUse"][0]["matcher"] = json!("Bash");
        refused(&settings, "/hooks/PreToolUse");
        let mut settings = good();
        settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"] = json!("true");
        refused(&settings, "/hooks/PreToolUse");
    }

    #[test]
    fn refuses_a_missing_or_malformed_rule_list() {
        let mut settings = good();
        settings["permissions"]
            .as_object_mut()
            .unwrap()
            .remove("deny");
        refused(&settings, "/permissions/deny");
        let mut settings = good();
        settings["permissions"]["allow"] = json!([1]);
        refused(&settings, "/permissions/allow");
    }
}
