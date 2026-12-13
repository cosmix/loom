//! Classify the checkout before starting git. Calling the runner here would recurse.
//!
//! A managed stage worktree among the directory and all its ancestors decides
//! first, the outermost one: a stage can lay out any `.git` entry or loom state
//! below its worktree. A `.git` entry between the directory and that worktree
//! is an error, so the stage's index is never pinned for a nested repository
//! and that repository is never discovered. Outside a stage worktree the
//! nearest `.git` entry decides. Deliberate limit: a submodule or test
//! repository inside a stage worktree gets no host git; revisit if a host
//! caller must read one.

use anyhow::{bail, Context, Result};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::main_identity::main_identity_exists;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HostRoute {
    Worktree { repo_root: PathBuf, top: PathBuf },
    Main { repo_root: PathBuf },
    Unmanaged,
}

pub(crate) fn host_route(dir: &Path) -> Result<HostRoute> {
    let cwd = dir
        .canonicalize()
        .with_context(|| format!("cannot resolve git working directory {}", dir.display()))?;
    if let Some((repo_root, top)) = outermost_stage(&cwd) {
        refuse_nested_git(&cwd, &top)?;
        return Ok(HostRoute::Worktree { repo_root, top });
    }
    for top in cwd.ancestors() {
        if entry_exists(&top.join(".git"))? {
            return Ok(if main_identity_exists(&top.join(".loom/work")) {
                HostRoute::Main {
                    repo_root: top.to_path_buf(),
                }
            } else {
                HostRoute::Unmanaged
            });
        }
    }
    Ok(HostRoute::Unmanaged)
}

/// The repository root and top of the outermost `<root>/.worktrees/<id>` among
/// `dir` and its ancestors whose root holds the captured identity. The stage
/// can remove or replace its own `.git` entry, so none is required.
fn outermost_stage(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    dir.ancestors()
        .filter_map(|top| {
            let worktrees = top.parent().filter(|p| p.ends_with(".worktrees"))?;
            let root = worktrees.parent()?;
            main_identity_exists(&root.join(".loom/work"))
                .then(|| (root.to_path_buf(), top.to_path_buf()))
        })
        .last()
}

/// Refuse a `.git` entry from `dir` up to, excluding, the stage worktree `top`.
fn refuse_nested_git(dir: &Path, top: &Path) -> Result<()> {
    for between in dir.ancestors().take_while(|ancestor| *ancestor != top) {
        let entry = between.join(".git");
        if entry_exists(&entry)? {
            bail!(
                "loom will not run git: unexpected {} inside the stage worktree {}",
                entry.display(),
                top.display()
            );
        }
    }
    Ok(())
}

/// Count a dangling link as an entry and propagate any lookup failure.
pub(super) fn entry_exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("cannot inspect {}", path.display())),
    }
}
