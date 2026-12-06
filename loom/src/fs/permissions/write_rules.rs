//! Migrate inherited write denies to the enforceable `Edit(path)` spelling.
//!
//! Claude Code enforces file write restrictions through `Edit(path)` rules.
//! It warns about inherited `Write(path)` denies at session start and ignores them.

use super::state_root::is_loom_written_read_deny;
use crate::fs::docs_root::names_knowledge_dir;
use serde_json::{json, Map, Value};

/// Whether `text` names a knowledge directory under any docs root, in any
/// spelling a permission rule takes: relative, `//`-absolute or wrapped in
/// `Edit(...)` / `Write(...)`. Root-agnostic, so a rule left from before a
/// `loom docs move` matches too.
pub(crate) fn mentions_knowledge_dir(text: &str) -> bool {
    let starts = std::iter::once(0).chain(
        text.match_indices(['/', '('])
            .map(|(index, separator)| index + separator.len()),
    );
    starts
        .into_iter()
        .any(|start| names_knowledge_dir(&text[start..]))
}

/// The path argument of a `Write(<path>)` rule, or `None` for any other rule.
fn strip_write_rule(rule: &str) -> Option<&str> {
    rule.strip_prefix("Write(")?.strip_suffix(')')
}

/// Whether a permission promoted OUT of a worktree should be dropped.
///
/// `migrate_inert_write_denies` rewrites rather than drops, but that applies to
/// a file loom owns end to end. These rules travel the other way: from a
/// worktree the stage agent can write into the developer's main-repo config.
/// Rewriting one there would turn a rule that has never been enforced into one
/// that is, from a source loom does not control. Dropping an entry that
/// enforces nothing anywhere changes no behaviour.
pub(super) fn is_inert_write_permission(permission: &str) -> bool {
    permission.starts_with("Write(")
}

/// Migrate carried-forward `permissions.deny` entries out of the inert
/// `Write(...)` spelling.
///
/// Loom used to carry a user-authored `Write(...)` deny forward verbatim, on the
/// principle that it is conservative about inherited rules. That preserved a
/// rule which enforces nothing and warns on every session start, forever, so it
/// is now migrated to the form expressing the same intent:
///
/// - DROPPED when the path is blanket (`**` / `*`) or contains `../`. Enforced
///   as `Edit(...)` those deny the agent's own tree — `**` matches everything,
///   and a `../` pattern resolves to an ancestor of the settings file while `**`
///   crosses separators — which is why `sandbox::settings::generate_settings_json`
///   must never emit them. Removal costs no protection: the OS sandbox's write
///   side is an `allowOnly` list, not a deny list.
/// - DROPPED under a docs root's `loom/knowledge`, matching the carve-out in
///   `sandbox::settings::merge_existing_permissions`: such a deny would
///   permanently block the `loom knowledge` CLI subprocess.
/// - REWRITTEN to `Edit(<path>)` otherwise.
///
/// Non-`Write(...)` entries pass through untouched. Input order is preserved and
/// duplicates dropped, so a `Write(<p>)` migrating onto an `Edit(<p>)` already
/// in the list collapses into one entry.
pub(crate) fn migrate_inert_write_denies(rules: &[String]) -> Vec<String> {
    let mut migrated: Vec<String> = Vec::with_capacity(rules.len());
    for rule in rules {
        let entry = match strip_write_rule(rule) {
            Some(path) => {
                let path = path.trim();
                if matches!(path, "**" | "*")
                    || path.contains("../")
                    || mentions_knowledge_dir(path)
                {
                    continue;
                }
                format!("Edit({path})")
            }
            None => rule.clone(),
        };
        if !migrated.contains(&entry) {
            migrated.push(entry);
        }
    }
    migrated
}

/// Rewrite `permissions.deny` in a settings document through
/// [`migrate_inert_write_denies`], healing a file an older loom polluted with
/// `Write(...)` denies instead of waiting for the next stage spawn to regenerate
/// it. Non-string array entries are left as they are. Returns `true` on change.
pub(super) fn heal_inert_write_denies(settings_obj: &mut Map<String, Value>) -> bool {
    let Some(deny) = settings_obj
        .get_mut("permissions")
        .and_then(|p| p.get_mut("deny"))
        .and_then(|d| d.as_array_mut())
    else {
        return false;
    };
    let rules: Vec<String> = deny
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    let migrated = migrate_inert_write_denies(&rules);
    if migrated == rules {
        return false;
    }
    let non_strings: Vec<Value> = deny.iter().filter(|v| !v.is_string()).cloned().collect();
    *deny = migrated
        .into_iter()
        .map(|s| json!(s))
        .chain(non_strings)
        .collect();
    true
}

/// Drop every `permissions.deny` entry loom itself ever wrote in the
/// `Read(...)` shape.
///
/// Claude Code's Bash path validator refuses `rg`, `grep`, `diff`, `git`,
/// `cp` and `mv` on a relative path issued after a `cd` — with a
/// bypass-immune operator prompt — whenever ANY settings file carries ANY
/// `Read(...)` deny rule, regardless of the rule's path shape. Loom therefore
/// no longer writes a `Read(...)` deny anywhere: the daemon token files stay
/// protected by the OS-level `sandbox.filesystem.denyRead` list
/// (`state_root::token_deny_paths`) and, for the native file tools, by the
/// `loom-hooks/credential-guard.sh` PreToolUse guard. This prunes what OLDER loom
/// versions left behind — both the stale-shaped token denies and the current
/// parent-glob ones, since even the current shape now makes searches prompt —
/// via [`is_loom_written_read_deny`]. An operator's own `Read(...)` deny is
/// never loom's to remove; it is left in place, and `loom repair` reports it
/// separately so the operator can decide.
///
/// `loom init` heals `settings.local.json` and `settings.json` here rather
/// than leaving the prompts in place for every interactive session until the
/// next stage spawn regenerates the file; `loom repair --fix` heals worktree
/// copies. An absent `permissions.deny` is left absent. Returns `true` when
/// an entry was removed.
pub(crate) fn prune_loom_read_denies(settings_obj: &mut Map<String, Value>) -> bool {
    let Some(deny) = settings_obj
        .get_mut("permissions")
        .and_then(|permissions| permissions.get_mut("deny"))
        .and_then(|deny| deny.as_array_mut())
    else {
        return false;
    };
    let before = deny.len();
    deny.retain(|entry| !entry.as_str().is_some_and(is_loom_written_read_deny));
    deny.len() != before
}

/// [`prune_loom_read_denies`], plus the standard verbose notice when it
/// removed something. Shared by both `.claude/settings.json` and
/// `.claude/settings.local.json` call sites so each stays a one-liner.
pub(crate) fn prune_read_denies_verbose(
    settings_obj: &mut Map<String, Value>,
    verbose: bool,
) -> bool {
    let denies_removed = prune_loom_read_denies(settings_obj);
    if verbose && denies_removed {
        println!(
            "  Removed Read deny rule(s) that make searches prompt from .claude/settings.json"
        );
    }
    denies_removed
}
