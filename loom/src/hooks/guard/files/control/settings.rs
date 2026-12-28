//! Whether a new text of a shared settings file weakens loom's hooks.

use serde_json::Value;

use super::surfaces::Shared;
use crate::fs::permissions::is_loom_guard_command;
use crate::parser::shell_lex::parse;

/// Top-level Codex tables whose keys are names the user picks: a project path
/// or a server name may hold `hook`.
const NAMED_TABLES: &[&str] = &["projects", "mcp_servers"];

/// Variables that move loom's user config, or name the binary or the directories
/// its hooks run programs from. A settings file sets them for the hooks too.
const RELOCATING: &[&str] = &[
    "HOME",
    "LOOM_BIN",
    "LOOM_HOME",
    "LOOM_HOOKS_DIR",
    "LOOM_HOOK_PATH",
];

/// Whether replacing `before` with `after` turns hooks off, or changes or drops
/// what registers loom's.
pub(super) fn weakens(kind: Shared, before: &str, after: &str) -> bool {
    match kind {
        Shared::Claude | Shared::ClaudeLocal => claude_weakens(before, after),
        Shared::Codex => codex_hook_keys(before) != codex_hook_keys(after),
    }
}

/// Whether the Claude Code settings `text` hold a hook that runs loom.
pub(super) fn registers_loom(text: &str) -> bool {
    serde_json::from_str(text).is_ok_and(|settings| !loom_entries(&settings).is_empty())
}

fn claude_weakens(before: &str, after: &str) -> bool {
    let parsed = |text: &str| serde_json::from_str::<Value>(text).unwrap_or_default();
    let (before, after) = (parsed(before), parsed(after));
    let off = |settings: &Value| {
        !matches!(
            settings["disableAllHooks"],
            Value::Null | Value::Bool(false)
        )
    };
    let moved = RELOCATING
        .iter()
        .any(|name| before["env"][name] != after["env"][name]);
    if moved || (off(&after) && !off(&before)) {
        return true;
    }
    let mut kept = loom_entries(&after);
    loom_entries(&before)
        .iter()
        .any(|entry| match kept.iter().position(|other| other == entry) {
            Some(at) => {
                kept.swap_remove(at);
                false
            }
            None => true,
        })
}

/// One hook handler: its event, its matcher and the handler itself.
type Entry<'a> = (&'a str, &'a Value, &'a Value);

fn loom_entries(settings: &Value) -> Vec<Entry<'_>> {
    let mut entries = Vec::new();
    for (event, rules) in settings["hooks"].as_object().into_iter().flatten() {
        for rule in rules.as_array().into_iter().flatten() {
            for handler in rule["hooks"].as_array().into_iter().flatten() {
                if handler["command"].as_str().is_some_and(runs_loom) {
                    entries.push((event.as_str(), &rule["matcher"], handler));
                }
            }
        }
    }
    entries
}

/// A built-in guard, an installed script, or another command of the binary.
fn runs_loom(command: &str) -> bool {
    is_loom_guard_command(command)
        || command.contains("hooks/loom/")
        || parse(command).is_ok_and(|parsed| parsed.commands.iter().any(|c| c.invokes("loom")))
}

/// Every hook key of a Codex config with its value: the `hooks` table, which
/// holds the trust state, and the `features` flags, in a profile too.
fn codex_hook_keys(text: &str) -> Vec<(String, toml::Value)> {
    let mut found = Vec::new();
    for (key, value) in toml::from_str::<toml::Table>(text).unwrap_or_default() {
        if !NAMED_TABLES.contains(&key.as_str()) {
            collect(key, value, &mut found);
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

fn collect(path: String, value: toml::Value, found: &mut Vec<(String, toml::Value)>) {
    let name = path.rsplit('/').next().unwrap_or(&path);
    if name.to_ascii_lowercase().contains("hook") {
        found.push((path, value));
    } else if let toml::Value::Table(table) = value {
        for (key, value) in table {
            collect(format!("{path}/{key}"), value, found);
        }
    }
}
