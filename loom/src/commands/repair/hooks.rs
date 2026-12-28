//! Repair checks and fixes for the git pre-commit and reference-transaction
//! hooks and the committed `.claude/settings.json` permissions (hooks/env
//! belong in settings.local.json instead — see `settings_checks`).

use std::path::Path;

use anyhow::{bail, Result};

use super::{DetectedIssue, RepairAction, Severity};
use crate::fs::permissions::LOOM_PERMISSIONS;
use crate::git::hooks::{
    install_reference_transaction_hook, installable_hooks_dir,
    is_reference_transaction_hook_installed, reference_transaction_hook_occupied, HookInstall,
};
use crate::git::is_pre_commit_hook_installed;

#[cfg(test)]
mod tests;

/// Check the git hooks, Claude permissions, and the Codex and agy hook installations.
pub(super) fn check(repo_root: &Path) -> Vec<DetectedIssue> {
    let mut issues = Vec::new();

    // Outside a repository there is nothing to install into; `loom init`
    // bootstraps git first and installs the hooks in its startup repair.
    if repo_root.join(".git").is_dir() {
        issues.extend(pre_commit_issue(repo_root));
        issues.extend(reference_transaction_issue(repo_root));
    }

    if let Some(issue) = settings_permissions_issue(repo_root) {
        issues.push(issue);
    }
    if let Some(issue) = codex_hooks_issue_for(crate::fs::permissions::codex_hooks_need_install()) {
        issues.push(issue);
    }
    if let Some(issue) = agy_hooks_issue_for(crate::fs::permissions::agy_hooks_need_install()) {
        issues.push(issue);
    }

    issues
}

pub(super) fn agy_hooks_issue_for(needs_install: bool) -> Option<DetectedIssue> {
    needs_install.then(|| DetectedIssue {
        action: RepairAction::Workspace(super::workspace::WorkspaceFix::HookScripts),
        severity: Severity::Info,
        description: "agy hook installation incomplete or outdated".to_string(),
        fix_description: format!(
            "Install Loom's agy hooks: {}",
            crate::fs::permissions::AGY_HOOK_SUMMARY
        ),
    })
}

pub(super) fn codex_hooks_issue_for(needs_install: bool) -> Option<DetectedIssue> {
    needs_install.then(|| DetectedIssue {
        action: RepairAction::Workspace(super::workspace::WorkspaceFix::HookScripts),
        severity: Severity::Info,
        description: "Codex hook installation incomplete or outdated".to_string(),
        fix_description: "Install Loom's Codex-native hooks".to_string(),
    })
}

/// The issue for a hook that is not installed where loom may not write: repair can
/// do nothing, and the reason names `core.hooksPath`.
fn unwritable_hooks_dir_issue(repo_root: &Path, hook: &str) -> Option<DetectedIssue> {
    let reason = installable_hooks_dir(repo_root).err()?;
    Some(DetectedIssue {
        action: RepairAction::Manual,
        severity: Severity::Warning,
        description: format!("{hook} not installed: {reason:#}"),
        fix_description: "None: add the hook to that directory by hand, or change \
                          core.hooksPath"
            .to_string(),
    })
}

fn pre_commit_issue(repo_root: &Path) -> Option<DetectedIssue> {
    const HOOK: &str = "Git pre-commit hook";
    if is_pre_commit_hook_installed(repo_root) {
        return None;
    }
    unwritable_hooks_dir_issue(repo_root, HOOK).or_else(|| {
        Some(DetectedIssue {
            action: RepairAction::Workspace(super::workspace::WorkspaceFix::PreCommitHook),
            severity: Severity::Info,
            description: format!("{HOOK} not installed"),
            fix_description: "Install loom pre-commit hook".to_string(),
        })
    })
}

/// Description prefix of the reference-transaction hook issues.
pub(super) const REFERENCE_TRANSACTION_ISSUE: &str = "Git reference-transaction hook";

/// The issue for a missing reference-transaction hook, or for a hook another
/// tool owns, which `loom` reports and never overwrites. Without loom's hook
/// the target guard cannot attest operator moves of the target.
fn reference_transaction_issue(repo_root: &Path) -> Option<DetectedIssue> {
    if is_reference_transaction_hook_installed(repo_root) {
        return None;
    }
    if let Some(issue) = unwritable_hooks_dir_issue(repo_root, REFERENCE_TRANSACTION_ISSUE) {
        return Some(issue);
    }
    Some(if reference_transaction_hook_occupied(repo_root) {
        DetectedIssue {
            action: RepairAction::Manual,
            severity: Severity::Warning,
            description: format!("{REFERENCE_TRANSACTION_ISSUE} belongs to another tool"),
            fix_description: "None: loom never overwrites another tool's hook, so the target \
                              guard runs without attestation until loom's hook is added to it"
                .to_string(),
        }
    } else {
        DetectedIssue {
            action: RepairAction::Workspace(
                super::workspace::WorkspaceFix::ReferenceTransactionHook,
            ),
            severity: Severity::Info,
            description: format!("{REFERENCE_TRANSACTION_ISSUE} not installed"),
            fix_description: "Install loom reference-transaction hook".to_string(),
        }
    })
}

/// Install loom's reference-transaction hook. `Ok(false)` when it was already
/// in place; an error, with the hook untouched, when another tool owns it.
pub(super) fn fix_reference_transaction_hook(repo_root: &Path) -> Result<bool> {
    match install_reference_transaction_hook(repo_root)? {
        HookInstall::Installed => Ok(true),
        HookInstall::UpToDate => Ok(false),
        HookInstall::ForeignHookPresent => {
            bail!("The reference-transaction hook belongs to another tool; loom left it untouched")
        }
    }
}

/// Whether `.claude/settings.json` exists and carries every LOOM_PERMISSIONS entry.
fn settings_permissions_issue(repo_root: &Path) -> Option<DetectedIssue> {
    let settings_path = repo_root.join(".claude/settings.json");
    let parsed = parse_settings_json(&settings_path);

    let missing_reason = match &parsed {
        Some(val) if has_all_loom_permissions(val) => None,
        Some(_) => Some("permissions missing"),
        None => Some("file missing"),
    }?;

    Some(DetectedIssue {
        action: RepairAction::Workspace(super::workspace::WorkspaceFix::HooksAndSettings),
        severity: Severity::Info,
        description: format!("Project .claude/settings.json incomplete ({missing_reason})"),
        fix_description: "Restore permissions to .claude/settings.json".to_string(),
    })
}

fn parse_settings_json(settings_path: &Path) -> Option<serde_json::Value> {
    if !settings_path.exists() {
        return None;
    }
    std::fs::read_to_string(settings_path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
}

fn has_all_loom_permissions(val: &serde_json::Value) -> bool {
    val.get("permissions")
        .and_then(|p| p.get("allow"))
        .and_then(|a| a.as_array())
        .map(|arr| {
            let allowed: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
            LOOM_PERMISSIONS.iter().all(|perm| allowed.contains(perm))
        })
        .unwrap_or(false)
}

/// Install Claude Code, Codex and agy hooks, configure permissions, and rebuild the
/// skill keyword index. `verbose = true` (`loom repair --fix`) keeps today's
/// per-step output; `verbose = false` (`loom init`'s unattended repair pass)
/// does the identical work through the quiet variants and prints nothing.
pub(super) fn fix_hooks(repo_root: &Path, verbose: bool) -> Result<()> {
    use crate::fs::permissions::{ensure_loom_permissions, ensure_loom_permissions_quiet};
    if verbose {
        fix_hooks_with(
            repo_root,
            install_client_hooks,
            ensure_loom_permissions,
            rebuild_skill_index,
            install_agy,
        )?;
    } else {
        fix_hooks_with(
            repo_root,
            install_client_hooks,
            ensure_loom_permissions_quiet,
            rebuild_skill_index_quiet,
            install_agy,
        )?;
    }
    Ok(())
}

pub(super) fn install_hook_assets() -> Result<()> {
    install_client_hooks()?;
    install_agy()
}

fn install_client_hooks() -> Result<()> {
    crate::fs::permissions::install_loom_hooks()?;
    crate::fs::permissions::install_codex_hooks()?;
    Ok(())
}

fn install_agy() -> Result<()> {
    crate::fs::permissions::install_agy_hooks().map(drop)
}

/// `agy` runs last: a hooks file of the user's that it cannot read must not
/// keep the Claude settings from being repaired.
pub(super) fn fix_hooks_with<I, P, R, A>(
    repo_root: &Path,
    install: I,
    permissions: P,
    rebuild: R,
    agy: A,
) -> Result<()>
where
    I: FnOnce() -> Result<()>,
    P: FnOnce(&Path) -> Result<()>,
    R: FnOnce() -> Result<()>,
    A: FnOnce() -> Result<()>,
{
    install()?;
    permissions(repo_root)?;
    rebuild()?;
    agy()
}

/// Rebuild the skill keyword index using the built-in skill_index command
fn rebuild_skill_index() -> Result<()> {
    crate::commands::skill_index::execute()
}

/// Quiet counterpart of [`rebuild_skill_index`] for the unattended repair path.
fn rebuild_skill_index_quiet() -> Result<()> {
    crate::commands::skill_index::execute_quiet()
}
