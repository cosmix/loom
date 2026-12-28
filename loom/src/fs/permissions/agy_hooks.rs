//! Loom's hooks for agy: their registration in agy's user-level hooks file,
//! `<gemini_dir>/config/hooks.json` (a JSON object keyed by hook name), and the
//! scripts and keyword index the context hooks read, under
//! `<gemini_dir>/config/hooks/loom`.
//!
//! agy gets every hook Codex gets that its contract can carry. A PreToolUse
//! answer can only refuse, so `prefer-modern-tools` and
//! `no-preexisting-failures`, which only advise, are not registered.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{json, Map, Value};
use tempfile::NamedTempFile;

use super::hooks::config::loom_command;
use super::hooks::install_loom_hooks_to;
use super::hooks::loom_bin::loom_binary;
use crate::assets::install::{default_paths, ensure_not_dangling_symlink};
use crate::parser::shell_lex::{lex, simple_commands};

/// The prefix of loom's top-level keys. A user may use it too, so a key loom no
/// longer writes is removed only when all it runs is loom.
const OWNED_PREFIX: &str = "loom-";
const SENSITIVE_FILES: &str = "loom-sensitive-files";
const SHELL_GUARDS: &str = "loom-shell-guards";
const CONTEXT: &str = "loom-context";

/// The guards of shell commands, which agy sends as `run_command`.
const COMMAND_GUARDS: &[&str] = &[
    "commit-filter",
    "git-add-guard",
    "worktree-isolation",
    "poll-guard",
];

/// Seconds agy gives one guard.
const GUARD_TIMEOUT: u64 = 10;
/// Seconds agy gives one context hook; its scripts are bounded well below.
const CONTEXT_TIMEOUT: u64 = 30;

/// What agy gets, for the install report and the repair text.
pub const AGY_HOOK_SUMMARY: &str = "the sensitive-files, commit-filter, git-add-guard, \
     worktree-isolation and poll-guard guards, and knowledge, skill and retrieval context \
     on session start and each new prompt";

/// What one install of loom's agy hooks placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgyInstall {
    pub hooks_file: PathBuf,
    /// Scripts placed in the agy hooks directory.
    pub scripts: usize,
}

impl AgyInstall {
    /// Refuse a hooks file the install could not replace: a dangling link, or
    /// anything but a JSON object. For callers that place other files first.
    pub fn check_destination(gemini_dir: &Path) -> Result<()> {
        read_root(&hooks_file(gemini_dir)).map(drop)
    }
}

/// Install loom's agy hooks when agy is present on this host; `None` when it
/// is not, with nothing written.
pub fn install_agy_hooks() -> Result<Option<AgyInstall>> {
    let gemini_dir = default_paths()?.gemini_dir;
    if !agy_present(&gemini_dir, cli_found()) {
        return Ok(None);
    }
    install_agy_hooks_to(&gemini_dir).map(Some)
}

/// Install loom's agy hooks under an explicit agy root, whether or not agy is
/// present. An unresolvable loom binary or a hooks file that cannot be read
/// fails before anything is written.
pub fn install_agy_hooks_to(gemini_dir: &Path) -> Result<AgyInstall> {
    install_with(gemini_dir, &loom_binary()?)
}

/// Whether agy is present and its hooks are missing or outdated.
pub fn agy_hooks_need_install() -> bool {
    default_paths().is_ok_and(|paths| {
        agy_present(&paths.gemini_dir, cli_found()) && agy_hooks_need_install_in(&paths.gemini_dir)
    })
}

/// Drift check for an explicit agy root. A malformed file and an unresolvable
/// loom binary count as drift; the install reports why.
pub fn agy_hooks_need_install_in(gemini_dir: &Path) -> bool {
    let Ok(loom_bin) = loom_binary() else {
        return true;
    };
    if !super::drift::hook_scripts_needing_install(&agy_hooks_dir(gemini_dir)).is_empty() {
        return true;
    }
    let Ok(mut root) = read_root(&hooks_file(gemini_dir)) else {
        return true;
    };
    let before = root.clone();
    merge_hooks(&mut root, &loom_bin);
    root != before
}

/// Where the scripts the context hooks run are installed.
pub fn agy_hooks_dir(gemini_dir: &Path) -> PathBuf {
    gemini_dir.join("config/hooks/loom")
}

fn cli_found() -> bool {
    crate::agy::find_agy_path().is_ok()
}

/// agy counts as present when its CLI is found or it has run, which leaves its
/// `antigravity-cli` directory. The `config` directory proves nothing:
/// `install-assets` creates it on a host without agy.
fn agy_present(gemini_dir: &Path, cli_found: bool) -> bool {
    cli_found || gemini_dir.join("antigravity-cli").is_dir()
}

pub(crate) fn hooks_file(gemini_dir: &Path) -> PathBuf {
    gemini_dir.join("config/hooks.json")
}

fn install_with(gemini_dir: &Path, loom_bin: &Path) -> Result<AgyInstall> {
    let path = hooks_file(gemini_dir);
    let mut root = read_root(&path)?;
    let scripts = install_loom_hooks_to(&agy_hooks_dir(gemini_dir))?;
    crate::skills::keyword_index::execute_for_agy(gemini_dir, false)?;
    let before = root.clone();
    merge_hooks(&mut root, loom_bin);
    if root != before {
        write_root(&path, &root)?;
    }
    Ok(AgyInstall {
        hooks_file: path,
        scripts,
    })
}

fn read_root(path: &Path) -> Result<Map<String, Value>> {
    ensure_not_dangling_symlink(path)?;
    if !path.exists() {
        return Ok(Map::new());
    }
    let bytes = fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    let value: Value = serde_json::from_slice(&bytes)
        .with_context(|| format!("Refusing to replace malformed {}", path.display()))?;
    value
        .as_object()
        .cloned()
        .with_context(|| format!("{} must contain a JSON object", path.display()))
}

/// Replace loom's entries with the current registrations and drop the ones no
/// longer registered. `"enabled": false` is the user's off switch for one entry
/// and survives the replacement.
fn merge_hooks(root: &mut Map<String, Value>, loom_bin: &Path) {
    let off = Value::Bool(false);
    let disabled: Vec<String> = root
        .iter()
        .filter(|(_, entry)| entry.get("enabled") == Some(&off))
        .map(|(name, _)| name.clone())
        .collect();
    root.retain(|name, entry| !(name.starts_with(OWNED_PREFIX) && runs_only_loom(entry)));
    for (name, mut entry) in desired_entries(loom_bin) {
        if disabled.iter().any(|other| other == name) {
            entry["enabled"] = off.clone();
        }
        root.insert(name.to_string(), entry);
    }
}

/// Whether `entry` registers hooks and every one of them runs loom for agy.
fn runs_only_loom(entry: &Value) -> bool {
    handlers(entry).is_some_and(|all| {
        !all.is_empty()
            && all
                .iter()
                .all(|handler| handler["command"].as_str().is_some_and(is_agy_command))
    })
}

/// The handlers of every event of `entry`, grouped under a matcher or not;
/// `None` for a shape loom does not write.
fn handlers(entry: &Value) -> Option<Vec<&Value>> {
    let mut handlers = Vec::new();
    for (key, rules) in entry.as_object()? {
        if key == "enabled" {
            continue;
        }
        for rule in rules.as_array()? {
            match rule.get("hooks") {
                Some(grouped) => handlers.extend(grouped.as_array()?),
                None => handlers.push(rule),
            }
        }
    }
    Some(handlers)
}

/// `<loom> hook run <guard> --agy` or `<loom> hook agy <event>` and nothing
/// else, with `<loom>` an absolute path.
fn is_agy_command(command: &str) -> bool {
    let tokens = lex(command);
    let commands = simple_commands(&tokens);
    let [only] = commands.as_slice() else {
        return false;
    };
    let words: Vec<&str> = only.words.iter().map(|word| word.value.as_str()).collect();
    only.redirect_targets.is_empty()
        && matches!(
            words.as_slice(),
            [program, "hook", "run", _, "--agy"] | [program, "hook", "agy", _]
                if Path::new(program).is_absolute()
        )
}

fn desired_entries(loom_bin: &Path) -> [(&'static str, Value); 3] {
    let handler = |arguments: String, timeout: u64| {
        json!({
            "type": "command",
            "command": loom_command(loom_bin, &arguments),
            "timeout": timeout
        })
    };
    let guard = |name: &str| handler(format!("hook run {name} --agy"), GUARD_TIMEOUT);
    let context = |event: &str| handler(format!("hook agy {event}"), CONTEXT_TIMEOUT);
    let shell: Vec<Value> = COMMAND_GUARDS.iter().map(|name| guard(name)).collect();
    [
        // `*` because agy's tool names differ from its documentation; the guard
        // sorts the tools itself.
        (
            SENSITIVE_FILES,
            json!({"PreToolUse": [{"matcher": "*", "hooks": [guard("sensitive-files")]}]}),
        ),
        (
            SHELL_GUARDS,
            json!({"PreToolUse": [{"matcher": "run_command", "hooks": shell}]}),
        ),
        // These two events take a flat handler list, without a matcher.
        (
            CONTEXT,
            json!({
                "SessionStart": [context("session-start")],
                "PreInvocation": [context("pre-invocation")]
            }),
        ),
    ]
}

/// Atomic replace. A symlinked hooks file is written through to its target, so
/// the link itself stays.
fn write_root(path: &Path, root: &Map<String, Value>) -> Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let parent = target.parent().context("agy hooks path has no parent")?;
    fs::create_dir_all(parent).with_context(|| format!("Failed to create {}", parent.display()))?;
    let mut body = serde_json::to_string_pretty(root)?;
    body.push('\n');

    let mut temp = NamedTempFile::new_in(parent)
        .with_context(|| format!("Failed to create temporary file in {}", parent.display()))?;
    temp.write_all(body.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(&target)
        .map_err(|error| error.error)
        .with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
#[path = "agy_hooks_tests.rs"]
mod tests;
