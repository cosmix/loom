//! `loom docs show` and `loom docs move`, and the docs root notices `loom init`
//! and `loom run` print.

mod git_ops;
mod output;
mod refuse;
mod rewrite;
mod snapshot;
mod transaction;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_hardening;
#[cfg(test)]
mod tests_safety;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::fs::docs_root::{docs_root_preference, resolve_docs_root, DocsRoot};
use crate::git::revision::toplevel;
use snapshot::FileSnapshot;

/// What a finished `loom docs move` did.
#[derive(Debug)]
pub struct MoveReport {
    /// The root the tree moved from.
    pub from: DocsRoot,
    /// The root the tree moved to.
    pub to: DocsRoot,
    /// Up to 20 tracked files that still mention `<from>/`.
    pub stale_mentions: Vec<PathBuf>,
    /// How many tracked files still mention `<from>/`.
    pub stale_mention_count: usize,
    /// Why staging failed and the `git add` command to run, when it did.
    pub staging_warning: Option<String>,
}

/// The top of the work tree holding the current directory.
fn current_repo_root() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("reading the current directory")?;
    toplevel(&cwd)
}

/// `loom docs show`: the root in force, the step that chose it and the
/// preference. A conflict between two trees is an error.
pub fn show() -> Result<()> {
    let repo_root = current_repo_root()?;
    let preference = docs_root_preference(&repo_root)?;
    let resolution = resolve_docs_root(&repo_root, preference.as_ref())?;
    output::print_show(&repo_root, &resolution);
    Ok(())
}

/// `loom docs move <target>`: move the tree, stage it and print the next steps.
pub fn move_to(target: &str) -> Result<()> {
    let repo_root = current_repo_root()?;
    let preference = docs_root_preference(&repo_root)?;
    let report = move_docs_root(&repo_root, target)?;
    output::print_move(&repo_root, &report, preference.as_ref());
    Ok(())
}

/// Print the docs root notices: with `at_init`, the note for a root adopted
/// from an existing `doc/` or `docs/`; always, the mismatch line. A conflict
/// between two trees is an error.
pub fn docs_root_notice(repo_root: &Path, at_init: bool) -> Result<()> {
    let preference = docs_root_preference(repo_root)?;
    let resolution = resolve_docs_root(repo_root, preference.as_ref())?;
    if at_init {
        if let Some(line) = output::adopted_line(&resolution) {
            println!("{line}");
        }
    }
    if let Some(line) = output::mismatch_line(&resolution) {
        println!("{line}");
    }
    Ok(())
}

/// Move the docs root of `repo_root` to `target` and stage the move; never
/// commits. Every refusal is checked, and every rewritten input read, before
/// the first rename; a failure after it restores the files and the tree.
pub fn move_docs_root(repo_root: &Path, target: &str) -> Result<MoveReport> {
    let to = DocsRoot::parse(target)?;
    let preference = docs_root_preference(repo_root)?;
    let resolution = resolve_docs_root(repo_root, preference.as_ref())?;
    refuse::check_target(&resolution.root, &to)?;
    refuse::check_tree_exists(&resolution, &to)?;
    let from = resolution.root;
    refuse::check_all(repo_root, &from, &to)?;
    let rewrites = transaction::collect(repo_root, &from, &to)
        .context("reading the files loom docs move rewrites")?;
    // The index is unchanged by the rename, but read it first so a failure
    // refuses the move before the tree is touched.
    let tracked = git_ops::tracked_files(repo_root, &from)
        .context("listing the tracked files under the old root")?;
    apply(repo_root, &from, &to, &rewrites)?;
    let staging_warning = git_ops::stage(repo_root, &from, &to, &tracked);
    let (stale_mentions, stale_mention_count) = git_ops::stale_mentions(repo_root, &from, &to);
    Ok(MoveReport {
        from,
        to,
        stale_mentions,
        stale_mention_count,
        staging_warning,
    })
}

/// Rename the tree, write the rewrites and clean the sandbox settings; on a
/// failure put the files and the tree back as they were.
fn apply(
    repo_root: &Path,
    from: &DocsRoot,
    to: &DocsRoot,
    rewrites: &[transaction::Rewrite],
) -> Result<()> {
    let old_dir = repo_root.join(from.path());
    let new_dir = repo_root.join(to.path());
    // The settings step edits the file in place outside the rewrite set, so the
    // rollback needs its own copy; taken before the first rename so a file that
    // cannot be read refuses the move.
    let settings = FileSnapshot::take(&repo_root.join(".claude").join("settings.local.json"))?;
    let moved = transaction::rename_tree(&old_dir, &new_dir)?;
    let written = transaction::write_all(rewrites).and_then(|()| {
        clean_settings(repo_root).map_err(|error| restore_files(error, rewrites, &settings))
    });
    if let Err(error) = written {
        return Err(match transaction::undo_rename(&old_dir, &new_dir, &moved) {
            Ok(()) => error.context("the move was rolled back"),
            Err(undo) => error.context(format!("rolling back the rename failed: {undo:#}")),
        });
    }
    if matches!(moved, transaction::Moved::Entries(_)) {
        if let Err(error) = std::fs::remove_dir(&old_dir) {
            tracing::warn!("cannot remove the emptied {}: {error}", old_dir.display());
        }
    }
    Ok(())
}

/// Strip the stale knowledge rules from the sandbox settings. The last fault
/// point sits after the settings are written, where the rollback must undo them.
fn clean_settings(repo_root: &Path) -> Result<()> {
    crate::commands::repair::fix_sandbox_settings(repo_root)
        .context("stripping stale knowledge rules from sandbox settings")?;
    transaction::fault("settings").context("finishing the sandbox settings step")
}

/// Put the rewritten files and the settings file back after a failed settings
/// step; the error names what could not be restored.
fn restore_files(
    error: anyhow::Error,
    rewrites: &[transaction::Rewrite],
    settings: &FileSnapshot,
) -> anyhow::Error {
    let failures: Vec<String> = [transaction::restore(rewrites), settings.restore()]
        .into_iter()
        .filter_map(Result::err)
        .map(|undo| format!("{undo:#}"))
        .collect();
    if failures.is_empty() {
        return error;
    }
    error.context(format!(
        "restoring rewritten files failed: {}",
        failures.join("; ")
    ))
}
