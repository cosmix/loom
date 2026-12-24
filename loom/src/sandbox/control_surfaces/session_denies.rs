//! The write denies every session capsule carries
//! (`doc/plans/PLAN-loom-state-confinement.md`, sections 10 and 11), in both
//! layers: a `sandbox.filesystem.denyWrite` path binds Bash and everything it
//! runs, and a `permissions.deny` `Edit` rule binds the native file tools,
//! which do not run under the OS sandbox. A deny wins over any allow in both.
//!
//! Every entry is a literal path, and an `Edit` rule may add a trailing `/**`
//! to a literal directory: any other wildcard risks a recursive expansion, so
//! a path no rule can name literally refuses the spawn.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

#[path = "session_denies_ref_store.rs"]
mod ref_store;

use ref_store::deny_reflogs_and_packed_refs;

use super::host_dirs::try_ensure_denied_dir;
use super::{home_surfaces, push_unique, surface_path, GLOB_CHARS};
use crate::git::worktree::partition_admin_dirs;

/// Where a session runs, and what else its capsule denies.
pub(crate) struct DenyInputs<'a> {
    /// The canonical repository root.
    pub repo_root: &'a Path,
    /// The canonical state root (`<repo>/.loom/work`).
    pub state_root: &'a Path,
    /// The stage worktree the session runs in; `None` when it runs in the
    /// checkout.
    pub worktree: Option<&'a Path>,
    /// Every directory holding an executable loom's hooks run.
    pub executable_dirs: &'a [PathBuf],
    /// Every root a session could write
    /// (`sandbox::control_surfaces::session_writable_roots`, threaded through
    /// as `HostFacts::writable_roots`, plus every stage's cache root that
    /// `launch/prepare/host/roots.rs::writable_roots` adds): the scratch root, each stage's
    /// `allowWrite` grants, the package-manager caches, and the
    /// stage cache roots. An `executable_dirs` entry that is an ancestor of
    /// one is skipped, on top of `repo_root` and `worktree` below.
    pub writable_roots: &'a [PathBuf],
}

/// Both deny layers of one capsule.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct SessionDenies {
    /// `sandbox.filesystem.denyWrite` paths.
    pub deny_write: Vec<String>,
    /// `permissions.deny` `Edit` rules.
    pub edit: Vec<String>,
}

/// The capsule's write denies: the state root (`.loom`), every section 11
/// control surface, the git administrative
/// directories of the worktrees that exist now
/// ([`deny_worktree_admin_dirs`]), and by location the worktree's own
/// `.loom` and `.claude`, or from the checkout its `.worktrees` and
/// `.claude`, each created first when absent; a failure to create one is logged
/// and its deny stands. The home directory's surfaces are
/// created by [`super::ControlSurfaces::ensure_home_dirs`].
///
/// An `executable_dirs` entry that is an ancestor of, or equal to, the
/// repository root, the stage worktree, or any other session-writable root
/// (`is_ancestor_of_writable_root`) is skipped: denying it would deny writes
/// across its entire subtree, including the writable root itself, and it
/// needs no deny anyway — a write outside the session's grants is already
/// refused by the sandbox's `allowOnly` default.
pub(crate) fn session_denies(inputs: &DenyInputs<'_>) -> Result<SessionDenies> {
    let repo = inputs.repo_root;
    let mut denies = SessionDenies::default();
    // `<tmp>/claude-<uid>` stays writable, task output files included: it is
    // Claude Code's `TMPDIR`, and its Bash wrapper writes its cwd file there,
    // so a deny on it fails every sandboxed command. Linux skips `denyWrite`
    // globs, so no literal path can cover future `*/*/tasks` directories alone.
    denies.absolute(&repo.join(".loom"), true)?;
    denies.relative(".loom");
    for surface in home_surfaces() {
        denies.home(&surface);
    }
    deny_git_controls(&mut denies, inputs)?;
    for dir in inputs.executable_dirs {
        if is_ancestor_of_writable_root(dir, repo, inputs.worktree, inputs.writable_roots) {
            continue;
        }
        denies.absolute(dir, true)?;
    }
    match inputs.worktree {
        Some(worktree) => {
            // The relative `Edit(.loom/**)` above already binds the file tools here.
            let own_state = worktree.join(".loom");
            let own_claude = worktree.join(".claude");
            if worktree.is_dir() {
                try_ensure_denied_dir(&own_state);
                try_ensure_denied_dir(&own_claude);
            }
            push_unique(&mut denies.deny_write, literal(&own_state)?.to_string());
            denies.absolute(&own_claude, true)?;
            denies.relative(".claude");
        }
        None => {
            for dir in [".worktrees", ".claude"] {
                let path = repo.join(dir);
                if repo.is_dir() {
                    try_ensure_denied_dir(&path);
                }
                denies.absolute(&path, true)?;
                denies.relative(dir);
            }
        }
    }
    Ok(denies)
}

fn deny_git_controls(denies: &mut SessionDenies, inputs: &DenyInputs<'_>) -> Result<()> {
    let repo = inputs.repo_root;
    let pointer = repo.join(".git");
    let metadata = std::fs::symlink_metadata(&pointer);
    let has_anchor = crate::git::worktree::main_identity_exists(inputs.state_root);
    let identity = if has_anchor || metadata.as_ref().is_ok_and(|m| !m.is_dir()) {
        Some(crate::git::worktree::WorktreeGit::pinned_main(repo)?)
    } else {
        None
    };
    let linked_checkout = identity
        .as_ref()
        .is_some_and(|git| git.is_linked_checkout());
    if linked_checkout {
        denies.absolute(&pointer, false)?;
        push_unique(&mut denies.edit, edit_rule(".git", false));
    }
    if let Some(worktree) = inputs.worktree {
        // A stage session's own pointer: rewritten to name another git
        // directory, it makes the next unsandboxed git in the worktree (an
        // operator hook, the editor's git) run that directory's
        // `core.fsmonitor`. A single-file deny, so nothing nests beneath it.
        denies.absolute(&worktree.join(".git"), false)?;
        push_unique(&mut denies.edit, edit_rule(".git", false));
    }
    if let Err(error) = metadata {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error).context("cannot inspect checkout .git");
        }
    }
    let git_control = identity
        .as_ref()
        .and_then(|git| git.common_dir_path())
        .unwrap_or(&pointer);
    let hooks = git_control.join("hooks");
    if git_control.is_dir() {
        // Absent under an empty `init.templateDir`; hook installers need a directory.
        try_ensure_denied_dir(&hooks);
    }
    denies.absolute(&hooks, true)?;
    denies.absolute(&git_control.join("config"), false)?;
    denies.absolute(&git_control.join("config.worktree"), false)?;
    deny_modules_dir(denies, git_control)?;
    deny_reflogs_and_packed_refs(denies, git_control, inputs.worktree)?;
    deny_worktree_admin_dirs(denies, repo, git_control, inputs.worktree, linked_checkout)
}

/// Deny `<common dir>/modules`, where git keeps each submodule's configuration:
/// a command named there runs at the operator's next `git status`.
///
/// An absent directory is created first. Denying an absent path leaves a
/// placeholder file where git needs a directory, and skipping it lets the
/// session create `modules/<name>/config` for a later submodule init to use.
/// A linked worktree's own submodules live under `worktrees/<name>/modules`
/// and stay writable.
fn deny_modules_dir(denies: &mut SessionDenies, common: &Path) -> Result<()> {
    if !common.is_dir() {
        return Ok(());
    }
    let modules = common.join("modules");
    if let Err(error) = std::fs::create_dir(&modules) {
        if error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(error).with_context(|| format!("cannot create {}", modules.display()));
        }
    }
    let metadata = std::fs::symlink_metadata(&modules)
        .with_context(|| format!("cannot inspect {}", modules.display()))?;
    if metadata.is_symlink() {
        bail!(
            "cannot confine a session: {} is a symbolic link",
            modules.display()
        );
    }
    denies.absolute(&modules, true)
}

/// Deny the administrative directories `<common dir>/worktrees/<name>` by
/// their relation to the session at `worktree` ([`partition_admin_dirs`]).
///
/// The session's own directory stays writable, since `git add` writes its
/// `index`, except its `config.worktree`: with `extensions.worktreeConfig`
/// git reads that file, and it could name a command the daemon's pinned git
/// runs. Every other directory is denied whole, so no session writes another
/// stage's `HEAD`, `index`, `gitdir`, `logs/` or `config.worktree`. Nothing
/// is denied beneath a directory denied here: bubblewrap cannot create a
/// mount point inside a read-only bind, and a sibling directory vanishes
/// when its stage merges. The common directory, `refs/` and the object store
/// stay writable; its reflogs do not ([`deny_reflogs_and_packed_refs`]).
fn deny_worktree_admin_dirs(
    denies: &mut SessionDenies,
    repo: &Path,
    common: &Path,
    worktree: Option<&Path>,
    linked_checkout: bool,
) -> Result<()> {
    let own_worktree = worktree.or_else(|| linked_checkout.then_some(repo));
    let admin = partition_admin_dirs(repo, own_worktree)?;
    if let Some(own) = &admin.own {
        for name in ["config.worktree", "gitdir", "commondir"] {
            denies.absolute(&own.join(name), false)?;
        }
        // The checkout's files, when they are not this session's: git writes
        // through a link at either. A single-file deny lasts until the daemon
        // replaces the file; `git::runner` looks again ahead of each command.
        for name in ["HEAD", "index"] {
            let path = common.join(name);
            if crate::fs::safe_read::is_regular_no_follow(&path) {
                denies.absolute(&path, false)?;
            }
        }
    }
    for sibling in &admin.siblings {
        denies.absolute(sibling, true)?;
    }
    Ok(())
}

impl SessionDenies {
    /// Deny the absolute `path` in both layers; a `dir` denies what it holds.
    /// A permission rule takes `//` for an absolute path (a single `/` is
    /// project-relative there); the OS sandbox takes the plain path.
    pub(super) fn absolute(&mut self, path: &Path, dir: bool) -> Result<()> {
        self.absolute_edit(path, dir)?;
        push_unique(&mut self.deny_write, literal(path)?.to_string());
        Ok(())
    }

    /// Deny the absolute `path` to the file tools alone, for a path the OS
    /// sandbox must not mount over.
    pub(super) fn absolute_edit(&mut self, path: &Path, dir: bool) -> Result<()> {
        let rule = edit_rule(&format!("/{}", literal(path)?), dir);
        push_unique(&mut self.edit, rule);
        Ok(())
    }

    /// Deny a home-relative surface in rule form in both layers, spelled `~/`.
    fn home(&mut self, surface: &str) {
        let (path, dir) = surface_path(surface);
        push_unique(&mut self.deny_write, format!("~/{path}"));
        push_unique(&mut self.edit, edit_rule(&format!("~/{path}"), dir));
    }

    /// Deny the project-relative directory `dir` to the file tools; the OS
    /// sandbox gets its absolute spelling instead.
    fn relative(&mut self, dir: &str) {
        push_unique(&mut self.edit, edit_rule(dir, true));
    }
}

/// Whether `dir` is an ancestor of, or equal to, a root the session may
/// already write: the repository root, the worktree (inside one), or any
/// other entry of `writable_roots` (the scratch root, an `allowWrite` grant,
/// a package-manager cache, or a stage cache root). A `LOOM_HOOK_PATH`
/// entry lands here on nothing more than a PATH coincidence — e.g. `~/src` on
/// `PATH` with the repo checked out at `~/src/loom`, or `~/.cache` on `PATH`
/// above the stage cache root `~/.cache/loom/stage-cache/<hash>` — and denying
/// it would deny writes across
/// everything below it, the writable root included, rather than just the
/// executable it holds.
///
/// `repo_root` and `worktree` are compared as given, matching the historical
/// behaviour; `writable_roots` and `dir` are compared canonicalized where
/// they resolve on disk, since a root can reach the same directory through a
/// different spelling (macOS symlinks `/tmp` to `/private/tmp`).
fn is_ancestor_of_writable_root(
    dir: &Path,
    repo_root: &Path,
    worktree: Option<&Path>,
    writable_roots: &[PathBuf],
) -> bool {
    if repo_root.starts_with(dir) || worktree.is_some_and(|worktree| worktree.starts_with(dir)) {
        return true;
    }
    let dir = canonical_or_self(dir);
    writable_roots
        .iter()
        .any(|root| canonical_or_self(root).starts_with(&dir))
}

/// `path` canonicalized when it resolves on disk, unchanged otherwise: a
/// literal fallback lets a fixture path that exists only in a test compare
/// correctly, while a real path compares by what it actually resolves to.
fn canonical_or_self(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn edit_rule(path: &str, dir: bool) -> String {
    if dir {
        format!("Edit({path}/**)")
    } else {
        format!("Edit({path})")
    }
}

/// `path` as text a deny can name literally: valid UTF-8, no glob character.
fn literal(path: &Path) -> Result<&str> {
    let text = path.to_str().with_context(|| {
        format!(
            "cannot deny writing {}: the path is not valid UTF-8",
            path.display()
        )
    })?;
    if text.contains(GLOB_CHARS) {
        bail!(
            "cannot deny writing {text}: it holds a glob character, so no rule names it literally"
        );
    }
    Ok(text)
}

#[cfg(test)]
#[path = "tests_session_denies.rs"]
mod tests;

#[cfg(test)]
#[path = "tests_admin_dir_denies.rs"]
mod tests_admin_dir_denies;

#[cfg(test)]
#[path = "tests_ref_store_denies.rs"]
mod tests_ref_store_denies;

#[cfg(test)]
#[path = "tests_session_ref_moves.rs"]
mod tests_session_ref_moves;
