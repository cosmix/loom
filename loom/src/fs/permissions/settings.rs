//! Settings file management for loom permissions
//!
//! # Settings Files
//!
//! Loom uses two settings files in `.claude/`:
//!
//! ## `settings.json` - Team-shared permissions (committed to git)
//!
//! Contains generic permissions that apply to all Claude Code sessions in the project.
//! This file is safe to commit because it contains no user-specific paths.
//!
//! - **Permissions**: File access rules (e.g., `Read(.loom/work/**)`, `Bash(loom *)`)
//!
//! ## `settings.local.json` - User-local hooks and env (gitignored)
//!
//! Contains hooks and environment variables that reference user-specific paths
//! (e.g., `~/.claude/hooks/loom/`). This file is NOT committed to the repository.
//! - **Hooks**: Global event-triggered scripts (e.g., `commit-guard.sh`, `ask-user-pre.sh`)
//! - **Env**: `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` and other loom env vars
//!
//! Created/updated by `loom init`. Worktrees merge this with session-specific hooks at creation time.

use anyhow::{Context, Result};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

use super::hooks::{configure_loom_hooks, install_loom_hooks, install_loom_hooks_to};
use super::write_rules::{heal_inert_write_denies, prune_loom_read_denies};
use crate::fs::locking::locked_write;

mod hook_detection;
mod identity;
mod merge;
mod report;

pub use hook_detection::settings_json_has_hooks;
pub use identity::{
    scrub_main_repo_settings_identity, scrub_session_identity_env, scrub_stale_work_dir_env,
    SESSION_IDENTITY_ENV_KEYS,
};

/// Read a settings file into a JSON value, creating its `.claude` directory and
/// defaulting to an empty object when the file does not exist yet.
fn load_settings_or_default(settings_path: &Path) -> Result<Value> {
    if let Some(claude_dir) = settings_path.parent() {
        if !claude_dir.exists() {
            fs::create_dir_all(claude_dir).with_context(|| {
                format!(
                    "Failed to create .claude directory at {}",
                    claude_dir.display()
                )
            })?;
        }
    }
    if !settings_path.exists() {
        return Ok(json!({}));
    }
    let content = fs::read_to_string(settings_path)
        .with_context(|| format!("Failed to read {}", settings_path.display()))?;
    serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse {} as JSON", settings_path.display()))
}

/// Borrow a JSON value as a mutable object map, or error with a labeled message.
fn require_object<'a>(value: &'a mut Value, label: &str) -> Result<&'a mut Map<String, Value>> {
    value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("{label} must be a JSON object"))
}

/// Absolute twin of `LOOM_PERMISSIONS`'s static
/// `Bash(~/.claude/hooks/loom/codex-forward.sh:*)` allow entry, naming the
/// wrapper in the installed hooks directory (`assets::install::claude_hooks_dir`).
///
/// `loom-hooks/codex-forward-guard.sh` accepts this absolute wrapper path, but
/// Claude Code Bash allow rules do not expand `~`. The spelling embeds the
/// home directory, so it goes in the session capsule settings
/// (`capsule_settings`), generated at launch and never committed; it must
/// never reach the committed `settings.json` (`merge_permissions` removes it).
///
/// `None` if the home directory can't be determined; callers skip the entry.
pub(crate) fn codex_forward_home_allow_entry() -> Option<String> {
    let hooks_dir = crate::assets::install::claude_hooks_dir()?;
    Some(format!(
        "Bash({}:*)",
        hooks_dir.join("codex-forward.sh").display()
    ))
}

/// Ensure `.claude/settings.json` has loom permissions configured
///
/// This function:
/// 1. Installs loom hook scripts to the installed hooks directory
/// 2. Creates `.claude/` directory if it doesn't exist
/// 3. Creates `settings.json` if it doesn't exist
/// 4. Merges loom permissions into existing file without duplicates
/// 5. Migrates hooks/env from settings.json to settings.local.json (if present)
/// 6. Writes hooks + env to settings.local.json
///
/// Worktrees will merge this config with session-specific hooks at creation time.
pub fn ensure_loom_permissions(repo_root: &Path) -> Result<()> {
    ensure_loom_permissions_to(repo_root, None)
}

/// Testable variant: pass `Some(dir)` to redirect hook installation to a temp directory.
/// Production callers use `ensure_loom_permissions` which passes `None` (installs to `assets::install::claude_hooks_dir`).
pub fn ensure_loom_permissions_to(repo_root: &Path, hooks_dir: Option<&Path>) -> Result<()> {
    ensure_loom_permissions_inner(repo_root, hooks_dir, true)
}

/// Quiet variant of [`ensure_loom_permissions_to`] for `loom init`'s
/// unattended workspace-repair pass: does the identical work but prints
/// nothing, so `loom init` can render its own single "Repaired: ..." line
/// instead of these diagnostics.
pub fn ensure_loom_permissions_quiet(repo_root: &Path) -> Result<()> {
    ensure_loom_permissions_inner(repo_root, None, false)
}

fn ensure_loom_permissions_inner(
    repo_root: &Path,
    hooks_dir: Option<&Path>,
    verbose: bool,
) -> Result<()> {
    let hooks_installed = match hooks_dir {
        Some(dir) => install_loom_hooks_to(dir)?,
        None => install_loom_hooks()?,
    };
    if verbose && hooks_installed > 0 {
        println!("  Installed {hooks_installed} loom hook(s)");
    }

    let settings_path = repo_root.join(".claude").join("settings.json");
    let mut settings = load_settings_or_default(&settings_path)?;
    let settings_obj = require_object(&mut settings, "settings.json")?;

    // Merge loom's permission grants into permissions.allow (see merge::merge_permissions).
    let (added_permissions, removed_permissions) = merge::merge_permissions(settings_obj)?;

    // Install the destination before removing any owned project registrations.
    ensure_loom_hooks_local_inner(repo_root, verbose)?;

    // Remove owned registrations and stale Loom environment from the project file.
    let migrated = migrate_hooks_to_local(settings_obj);
    let denies_removed = super::write_rules::prune_read_denies_verbose(settings_obj, verbose);
    let attribution_added = merge::ensure_no_attribution(settings_obj);

    // Write back if we made any changes
    if added_permissions > 0
        || removed_permissions > 0
        || migrated
        || denies_removed
        || attribution_added
    {
        write_settings_json(&settings, &settings_path)?;

        if verbose {
            report_permission_changes(added_permissions, removed_permissions, migrated);
        }
    } else if verbose {
        println!("  Claude Code permissions already configured");
    }

    Ok(())
}

fn write_settings_json(settings: &Value, path: &Path) -> Result<()> {
    let content =
        serde_json::to_string_pretty(settings).context("Failed to serialize settings to JSON")?;
    locked_write(path, &content).with_context(|| format!("Failed to write {}", path.display()))
}

fn report_permission_changes(added_permissions: usize, removed_permissions: usize, migrated: bool) {
    if added_permissions > 0 {
        println!("  Updated .claude/settings.json with {added_permissions} loom permission(s)");
    }
    if removed_permissions > 0 {
        println!("  Removed {removed_permissions} retired permission grant(s)");
    }
    if migrated {
        println!("  Removed migrated Loom hooks/env from .claude/settings.json");
    }
}

/// Write loom hooks and env vars to `.claude/settings.local.json`
///
/// This merges loom hooks and environment variables into the existing
/// settings.local.json (which may already contain sandbox config and
/// runtime permissions). User-specific paths in hooks make this file
/// unsuitable for committing to git.
pub fn ensure_loom_hooks_local(repo_root: &Path) -> Result<()> {
    ensure_loom_hooks_local_inner(repo_root, true)
}

fn ensure_loom_hooks_local_inner(repo_root: &Path, verbose: bool) -> Result<()> {
    let settings_local_path = repo_root.join(".claude").join("settings.local.json");
    let mut settings = load_settings_or_default(&settings_local_path)?;

    // Ensure settings is an object
    let settings_obj = require_object(&mut settings, "settings.local.json")?;

    // Configure hooks
    let hooks_configured = configure_loom_hooks(settings_obj)?;

    let env_configured = configure_agent_teams_env(settings_obj)?;

    // Drop stale per-session identity env vars left behind by older loom
    // versions (they used to be written here by knowledge-stage spawns and
    // would shadow the wrapper script's fresh exports in every later session),
    // and a LOOM_WORK_DIR pin left behind by a since-deleted .loom/work/ (e.g. a
    // `loom repair --fix` run). Both heals are reported as one change below.
    let stale_env_removed =
        scrub_session_identity_env(&mut settings) | scrub_stale_work_dir_env(&mut settings);
    let settings_obj = require_object(&mut settings, "settings.local.json")?;

    let worktree_configured = disable_subagent_worktree_isolation(settings_obj)?;

    // Heals inert `Write(...)` spellings and loom-written `Read(...)` denies;
    // see doc/loom/knowledge/concerns.md § "No Read(...) Deny Rule May Exist".
    let denies_migrated =
        heal_inert_write_denies(settings_obj) | prune_loom_read_denies(settings_obj);

    let changes = [
        (hooks_configured, "Configured loom hooks"),
        (env_configured, "Configured agent teams env var"),
        (worktree_configured, "Disabled worktree isolation"),
        (stale_env_removed, "Removed stale session env vars"),
        (
            denies_migrated,
            "Removed Read deny rules that make searches prompt",
        ),
    ];

    report::write_settings_local_if_changed(&settings, &settings_local_path, &changes, verbose)
}

fn configure_agent_teams_env(settings_obj: &mut Map<String, Value>) -> Result<bool> {
    let env_map = super::drift::coerced_object(settings_obj, "env")?;
    if env_map.contains_key("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS") {
        return Ok(false);
    }
    env_map.insert(
        "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS".to_string(),
        json!("1"),
    );
    Ok(true)
}

fn disable_subagent_worktree_isolation(settings_obj: &mut Map<String, Value>) -> Result<bool> {
    // Disable Claude Code's worktree isolation for subagents in the main repo.
    //
    // Knowledge stages (and interactive sessions) run in the main checkout
    // rather than a loom worktree. With Claude Code's default bgIsolation
    // ("worktree"), their subagents would be forced into nested git worktrees,
    // leaving stray branches behind. "none" lets subagents edit the checkout
    // directly. Worktree stage sessions get the same setting via the sandbox
    // settings generator. (Claude Code v2.1.143+; older versions ignore it.)
    let worktree_map = super::drift::coerced_object(settings_obj, "worktree")?;
    if worktree_map.get("bgIsolation") == Some(&json!("none")) {
        return Ok(false);
    }
    worktree_map.insert("bgIsolation".to_string(), json!("none"));
    Ok(true)
}

/// Remove owned hooks and environment after the local destination is written.
///
/// Returns true if any migration was performed.
fn migrate_hooks_to_local(settings_obj: &mut serde_json::Map<String, Value>) -> bool {
    let mut migrated = false;

    if let Some(hooks) = settings_obj.get_mut("hooks").and_then(Value::as_object_mut) {
        hooks.retain(|_, value| {
            let Some(rules) = value.as_array_mut() else {
                return true;
            };
            let changed = super::hooks::ownership::remove_owned(
                rules,
                crate::assets::install::claude_hooks_dir().as_deref(),
            );
            migrated |= changed;
            !changed || !rules.is_empty()
        });
        if migrated && hooks.is_empty() {
            settings_obj.remove("hooks");
        }
    }

    // Remove CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS and stale per-session
    // identity from env in settings.json (very old loom versions persisted
    // identity here; it shadows the wrapper's exports in every session)
    if let Some(env) = settings_obj.get_mut("env").and_then(|v| v.as_object_mut()) {
        if env.remove("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS").is_some() {
            migrated = true;
        }
        for key in SESSION_IDENTITY_ENV_KEYS {
            if env.remove(*key).is_some() {
                migrated = true;
            }
        }
        // If env is now empty, remove it entirely
        if env.is_empty() {
            settings_obj.remove("env");
        }
    }

    migrated
}

#[cfg(test)]
mod tests;
