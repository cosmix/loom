//! Every condition under which `loom docs move` refuses, checked before the
//! first filesystem change.

use std::io;
use std::path::Path;

use anyhow::{bail, Context, Result};

use super::git_ops;
use crate::fs::docs_root::{DocsRoot, DocsRootResolution, DocsRootSource};
use crate::plan_server::lock::{acquire, Acquired};

/// Refuse a root that was adopted, preferred or defaulted rather than found
/// holding a loom tree: renaming a user's own `docs/` would leave neither name
/// resolving, since only a tree resolves by itself.
pub(super) fn check_tree_exists(resolution: &DocsRootResolution, new: &DocsRoot) -> Result<()> {
    if resolution.source == DocsRootSource::Tree {
        return Ok(());
    }
    let old = &resolution.root;
    bail!(
        "{}/ holds no loom tree ({}loom/knowledge); nothing to move: \
         set docs.root with loom config -k docs.root {} instead",
        old.name(),
        old.prefix(),
        new.name()
    )
}

/// Refuse a target that names the current root, or names it in another case.
pub(super) fn check_target(old: &DocsRoot, new: &DocsRoot) -> Result<()> {
    if old == new {
        bail!("the docs root is already {}/; nothing to move", old.name());
    }
    if old.name().eq_ignore_ascii_case(new.name()) {
        bail!(
            "{} differs from the current docs root {} only by letter case; \
             a case-insensitive filesystem would treat them as one directory",
            new.name(),
            old.name()
        );
    }
    Ok(())
}

/// Run every refusal in order; the first that applies is the error.
pub(super) fn check_all(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Result<()> {
    check_old_root(repo_root, old)?;
    check_main_checkout(repo_root)?;
    check_worktrees(repo_root)?;
    check_daemon(repo_root)?;
    check_planner(repo_root)?;
    check_plan_in_progress(repo_root)?;
    check_clean(repo_root, old, new)?;
    check_target_kind(repo_root, new)?;
    check_collisions(repo_root, old, new)
}

fn check_old_root(repo_root: &Path, old: &DocsRoot) -> Result<()> {
    let is_dir = std::fs::symlink_metadata(repo_root.join(old.path()))
        .map(|meta| meta.file_type().is_dir())
        .unwrap_or(false);
    if !is_dir {
        bail!(
            "the docs root {}/ does not exist as a directory; there is nothing to move",
            old.name()
        );
    }
    Ok(())
}

fn check_main_checkout(repo_root: &Path) -> Result<()> {
    let git = std::fs::symlink_metadata(repo_root.join(".git"));
    if git.is_ok_and(|meta| meta.file_type().is_file()) {
        bail!(
            "{} is a linked worktree; run loom docs move in the main checkout",
            repo_root.display()
        );
    }
    Ok(())
}

fn check_worktrees(repo_root: &Path) -> Result<()> {
    let entries = match std::fs::read_dir(repo_root.join(".worktrees")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => bail!("cannot read .worktrees/ ({error}); refusing to move the docs root while stage worktrees may exist"),
        Ok(entries) => entries,
    };
    let mut names = entries
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()
        .context("reading .worktrees/")?;
    if names.is_empty() {
        return Ok(());
    }
    names.sort();
    bail!(
        ".worktrees/ holds {}: stage worktrees are cut from the old tree; \
         finish or remove every worktree (loom clean --worktrees) before moving the docs root",
        names.join(", ")
    )
}

fn check_daemon(repo_root: &Path) -> Result<()> {
    if crate::daemon::DaemonServer::is_running(&repo_root.join(".loom").join("work")) {
        bail!("the loom daemon is running; stop it (loom stop) before moving the docs root");
    }
    Ok(())
}

/// A planner server holds its lock file. A missing lock file means no server
/// and is never created; a lock this process gets is released at once.
pub(super) fn check_planner(repo_root: &Path) -> Result<()> {
    let (paths, _) = crate::planning::runtime::server_runtime_paths(repo_root)?;
    if std::fs::symlink_metadata(&paths.lock).is_err() {
        return Ok(());
    }
    match acquire(&paths.lock)? {
        Acquired::Held(guard) => {
            drop(guard);
            Ok(())
        }
        Acquired::Running(record) => bail!(
            "a loom plan server (pid {}) is running for this project; stop it before moving the docs root",
            record.pid
        ),
    }
}

fn check_plan_in_progress(repo_root: &Path) -> Result<()> {
    let work_dir = repo_root.join(".loom").join("work");
    let config = crate::fs::work_dir::config_sections::read_config(&work_dir)?;
    let source = config
        .get("plan")
        .and_then(|plan| plan.get("source_path"))
        .and_then(|item| item.as_str())
        .filter(|path| !path.is_empty());
    if let Some(source) = source {
        bail!(
            "a plan in progress ({source}) records paths under the old root; run loom clean first"
        );
    }
    Ok(())
}

fn check_clean(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Result<()> {
    let dirty = git_ops::dirty_paths(repo_root, old, new)?;
    if dirty.is_empty() {
        return Ok(());
    }
    bail!(
        "uncommitted changes would be mixed into the move; commit, stash or remove them first:\n  {}",
        dirty.join("\n  ")
    )
}

fn check_target_kind(repo_root: &Path, new: &DocsRoot) -> Result<()> {
    match std::fs::symlink_metadata(repo_root.join(new.path())) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => bail!("cannot inspect {}/: {error}", new.name()),
        Ok(meta) if meta.file_type().is_dir() => Ok(()),
        Ok(_) => bail!(
            "{} exists and is not a real directory (a symlink or a file); loom docs move refuses to move into it",
            new.name()
        ),
    }
}

/// Refuse when any top-level entry of the old root already exists in the target.
fn check_collisions(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Result<()> {
    let target = repo_root.join(new.path());
    let mut colliding = Vec::new();
    for entry in std::fs::read_dir(repo_root.join(old.path()))
        .with_context(|| format!("reading {}/", old.name()))?
    {
        let name = entry?.file_name();
        if std::fs::symlink_metadata(target.join(&name)).is_ok() {
            colliding.push(name.to_string_lossy().into_owned());
        }
    }
    if colliding.is_empty() {
        return Ok(());
    }
    colliding.sort();
    bail!(
        "{} already exists in {}/; move or merge those entries by hand first",
        colliding.join(", "),
        new.name()
    )
}
