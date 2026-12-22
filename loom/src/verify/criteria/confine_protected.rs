//! What a confined command may neither change nor, for a secret, read inside
//! the tree it may write. Two kinds of tree have any: one that holds its
//! project's state root ([`protected`]), and a stage worktree ([`checked`]
//! adds its [`STAGE_CONTROL_DIRS`]).
//!
//! The first is the repository root, where a knowledge stage's criteria run.
//! There the tree holds the stage records and job files the daemon acts on, its tokens
//! and terminal histories, the repository's `.git` (whose configuration and
//! hooks git runs as the operator), the stage worktrees and the operator's
//! `.claude` settings. A session in the checkout gets the writes denied by
//! its capsule (`sandbox::control_surfaces::session_denies`, which leaves the
//! rest of `.git` writable for commits) and the secrets by its `denyRead`; a
//! command loom runs on the host for it gets them denied here, `.git` whole,
//! since a criterion commits nothing. The rest of the state root stays
//! readable: knowledge criteria run `loom memory pending` and
//! `loom knowledge check`.
//!
//! Under bubblewrap a secret is hidden by binding `/dev/null` over the file
//! that exists when the command starts. A secret created later stays readable,
//! and so does one replaced by a rename while the command runs: the daemon
//! publishes a token by writing `.<name>.<uuid>.tmp` beside it and renaming
//! that over it (`daemon::server::storage::publish_private_file`), which
//! detaches the cover in the command's mount namespace. Seatbelt denies by
//! path, so a replaced token stays hidden there; the temporary file is hidden
//! on neither. The daemon writes its tokens when it starts; the host child
//! creates the completion attestation key, else made on the first completion,
//! before a knowledge stage's criteria start
//! (`host_verify::child::JobTree::resolve`).
//!
//! In a stage worktree a criterion or test runs agent-written code. Were its
//! control directories writable, that code could plant settings the next
//! session there loads, or a request the daemon applies as the session. They
//! are read-only, but for the map cache `loom map` and `loom knowledge
//! context` refresh (`context::store::CACHE_RELATIVE_DIR`).
//!
//! A stage worktree's `.loom/work` is a symlink to the main checkout's state
//! root, outside the tree, so none of it is in reach. A knowledge-distill
//! stage's criteria get the one directory they read there, the memory
//! journals (`verify::criteria::memory_journals`), read-only. No secret sits in it or below
//! it, so nothing in the grant is hidden. Bubblewrap mounts the journals at
//! their canonical path and where the worktree's link reaches them; that
//! second path assumes the main checkout's state root is not itself a symlink
//! out of the checkout, as `host_verify::child::JobTree::resolve` does when it
//! finds the checkout from it.

use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::fs::permissions::state_root::{resolve_state_root, STATE_ROOT_SECRET_FILES};
use crate::fs::safe_fs::{safe_create_dir_all_in_workdir, safe_open_dirfd};
use crate::orchestrator::terminal::tmux::history_dir;
#[cfg(target_os = "linux")]
use crate::verify::criteria::MemoryJournals;

/// Entries of a tree holding its state root that stay read-only beside it.
const CHECKOUT_CONTROL_ENTRIES: [&str; 3] = [".git", ".worktrees", ".claude"];

/// Directories of a stage worktree no confined command may write.
/// `.loom-test` is the request directory of `loom test`.
const STAGE_CONTROL_DIRS: [&str; 3] = [".claude", ".loom", ".loom-test"];

/// The one directory under [`STAGE_CONTROL_DIRS`] that stays writable.
const STAGE_MAP_CACHE: &str = ".loom/cache";

/// Canonical paths inside a confined tree, each bound over it after the tree.
#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::verify::criteria) struct Protected {
    /// Read-only: the state root and [`CHECKOUT_CONTROL_ENTRIES`], and a stage
    /// worktree's [`STAGE_CONTROL_DIRS`].
    pub(in crate::verify::criteria) read_only: Vec<PathBuf>,
    /// Directories strictly between the tree and a read-only path, each bound
    /// onto itself, outermost first. The kernel refuses to rename a mount
    /// point (`EBUSY`), and a renamed ancestor would carry the read-only path
    /// out from under its bind.
    pub(in crate::verify::criteria) pinned: Vec<PathBuf>,
    /// Regular files whose content is hidden: the state root's secrets.
    pub(in crate::verify::criteria) hidden_files: Vec<PathBuf>,
    /// Directories whose content is hidden: the terminal histories.
    pub(in crate::verify::criteria) hidden_dirs: Vec<PathBuf>,
    /// Directories below a read-only path that stay writable: a stage
    /// worktree's [`STAGE_MAP_CACHE`]. Applied last.
    pub(in crate::verify::criteria) writable_inside: Vec<PathBuf>,
}

/// What a command confined to the canonical `tree` is kept from:
/// [`protected`], and for a stage worktree its control directories too, whether
/// or not the tree also holds a state root. Each absent one is created first:
/// an absent path cannot be bound, so the command could create it itself.
pub(in crate::verify::criteria) fn checked(tree: &Path) -> Result<Protected> {
    if !is_stage_worktree(tree) {
        return Ok(protected(tree));
    }
    for name in STAGE_CONTROL_DIRS.into_iter().chain([STAGE_MAP_CACHE]) {
        ensure_control_directory(tree, name)?;
    }
    let mut found = protected(tree);
    let controls = STAGE_CONTROL_DIRS.map(|name| tree.join(name));
    found
        .pinned
        .retain(|dir| !controls.iter().any(|control| dir.starts_with(control)));
    let cache = tree.join(STAGE_MAP_CACHE);
    // A state root linked into the cache keeps its protection: granting the
    // cache would reopen it.
    if !found.read_only.iter().any(|path| path.starts_with(&cache)) {
        found.writable_inside.push(cache);
    }
    for control in controls {
        if !found.read_only.contains(&control) {
            found.read_only.push(control);
        }
    }
    Ok(found)
}

/// Whether the canonical `tree` is a stage worktree, told by the path loom
/// chose. Its `.git` file does not decide: a command can replace that, and the
/// next command would then run without the protection. `.worktrees` is never a
/// link here: `git::worktree::real_worktree_path` refuses such a worktree.
fn is_stage_worktree(tree: &Path) -> bool {
    tree.parent()
        .is_some_and(|parent| parent.ends_with(".worktrees"))
}

/// Create `<tree>/<name>` when it is absent, following no link, and refuse
/// anything there that is not a real directory.
fn ensure_control_directory(tree: &Path, name: &str) -> Result<()> {
    if let Ok(meta) = tree.join(name).symlink_metadata() {
        anyhow::ensure!(
            meta.is_dir(),
            "the stage worktree's {name} is not a directory; loom runs no command in it"
        );
    }
    let handle = safe_open_dirfd(tree)?;
    safe_create_dir_all_in_workdir(handle.as_raw_fd(), Path::new(name), 0o700)
        .with_context(|| format!("prepare the stage worktree's {name}"))
}

/// What the canonical `tree` protects as the holder of the state root its
/// project keeps at `.loom/work`: nothing when it holds none. A stage
/// worktree's `.loom/work` is a symlink to the main checkout's, outside the
/// tree and so outside the confinement altogether; [`checked`] adds what a
/// stage worktree protects.
pub(in crate::verify::criteria) fn protected(tree: &Path) -> Protected {
    let Some(state_root) = resolve_state_root(tree).filter(|root| root.starts_with(tree)) else {
        return Protected::default();
    };
    let read_only = std::iter::once(state_root.clone())
        .chain(
            CHECKOUT_CONTROL_ENTRIES
                .iter()
                .map(|entry| tree.join(entry)),
        )
        .filter(|path| path.symlink_metadata().is_ok_and(|meta| !meta.is_symlink()))
        .collect::<Vec<PathBuf>>();
    let pinned = pinned_parents(tree, &read_only);
    let hidden_files = STATE_ROOT_SECRET_FILES
        .iter()
        .map(|name| state_root.join(name))
        .filter(|path| crate::fs::safe_read::is_regular_no_follow(path))
        .collect();
    let history = history_dir(&state_root);
    let hidden_dirs = history
        .symlink_metadata()
        .is_ok_and(|meta| meta.is_dir())
        .then_some(history)
        .into_iter()
        .collect();
    Protected {
        read_only,
        pinned,
        hidden_files,
        hidden_dirs,
        writable_inside: Vec::new(),
    }
}

/// The real directories strictly between `tree` and each of `read_only`,
/// outermost first, without duplicates: `<tree>/.loom` for `<tree>/.loom/work`.
/// None for a read-only path that is the tree itself (a `.loom/work` linked to
/// it), whose ancestors lie outside the confinement.
fn pinned_parents(tree: &Path, read_only: &[PathBuf]) -> Vec<PathBuf> {
    let mut pinned: Vec<PathBuf> = Vec::new();
    for path in read_only {
        let mut parents: Vec<&Path> = path
            .ancestors()
            .skip(1)
            .take_while(|ancestor| *ancestor != tree && ancestor.starts_with(tree))
            .filter(|ancestor| {
                ancestor
                    .symlink_metadata()
                    .is_ok_and(|meta| meta.is_dir() && !meta.is_symlink())
            })
            .collect();
        parents.reverse();
        for parent in parents {
            if !pinned.iter().any(|known| known == parent) {
                pinned.push(parent.to_path_buf());
            }
        }
    }
    pinned
}

/// Bubblewrap arguments that apply `protected` over the tree's read-write
/// bind, so they must follow it: each pinned directory bound writable onto
/// itself, before the read-only binds (a later self-bind would cover them),
/// each read-only path bound onto itself, each secret file covered by
/// `/dev/null`, each hidden directory by an empty read-only tmpfs, and last
/// each writable directory inside a read-only one bound onto itself.
#[cfg(target_os = "linux")]
pub(in crate::verify::criteria) fn bind(
    command: &mut std::process::Command,
    protected: &Protected,
) {
    for path in &protected.pinned {
        command.arg("--bind").arg(path).arg(path);
    }
    for path in &protected.read_only {
        command.arg("--ro-bind").arg(path).arg(path);
    }
    for file in &protected.hidden_files {
        command.arg("--ro-bind").arg("/dev/null").arg(file);
    }
    for dir in &protected.hidden_dirs {
        command.arg("--tmpfs").arg(dir).arg("--remount-ro").arg(dir);
    }
    for dir in &protected.writable_inside {
        command.arg("--bind").arg(dir).arg(dir);
    }
}

/// Seatbelt rules that apply `protected`; they must follow the rules allowing
/// the tree, since a later rule wins. A pinned directory is denied by
/// `literal`, which stops renaming it and leaves its other children writable
/// (unmeasured on a Seatbelt host). A writable directory inside a read-only
/// one is allowed last. Test builds render the rules on every host.
#[cfg(any(test, target_os = "macos"))]
pub(in crate::verify::criteria) fn seatbelt_rules(
    protected: &Protected,
    quote: impl Fn(&Path) -> String,
) -> String {
    let mut rules = String::new();
    for path in &protected.pinned {
        rules.push_str(&format!("(deny file-write* (literal {}))", quote(path)));
    }
    for path in &protected.read_only {
        rules.push_str(&format!("(deny file-write* (subpath {}))", quote(path)));
    }
    for path in protected.hidden_files.iter().chain(&protected.hidden_dirs) {
        rules.push_str(&format!(
            "(deny file-read* file-write* (subpath {}))",
            quote(path)
        ));
    }
    for path in &protected.writable_inside {
        rules.push_str(&format!("(allow file-write* (subpath {}))", quote(path)));
    }
    rules
}

/// Rules that keep a command from removing or renaming a writable directory
/// itself, as its mount point does under bubblewrap: a link left there refuses
/// every later run. They follow [`seatbelt_rules`], whose allowance covers the
/// directory too.
#[cfg(any(test, target_os = "macos"))]
pub(in crate::verify::criteria) fn seatbelt_mount_rules(
    protected: &Protected,
    quote: impl Fn(&Path) -> String,
) -> String {
    protected
        .writable_inside
        .iter()
        .map(|path| format!("(deny file-write* (literal {}))", quote(path)))
        .collect()
}

/// The rule that keeps a command from renaming, removing or changing the mode
/// of `tree` itself when it holds protected paths, as its mount point does
/// under bubblewrap; empty when it holds none. Seatbelt checks only a rename's
/// source and destination, and the other rules name paths below `tree`, so a
/// command could move the tree into its scratch, plant settings there and move
/// it back. The rule follows every rule allowing a write; entries below stay
/// writable. The directories above need none: a command writes the tree, its
/// Cargo homes, its scratch and its stage cache, and none of these holds the
/// tree.
#[cfg(any(test, target_os = "macos"))]
pub(in crate::verify::criteria) fn seatbelt_tree_rule(
    tree: &Path,
    protected: &Protected,
    quote: impl Fn(&Path) -> String,
) -> String {
    if *protected == Protected::default() {
        return String::new();
    }
    format!("(deny file-write* (literal {}))", quote(tree))
}

/// Bubblewrap arguments mounting `journals` read-only at their canonical path
/// and, when it differs, at the path the worktree's link reaches them.
#[cfg(target_os = "linux")]
pub(super) fn bind_memory_journals(command: &mut std::process::Command, journals: &MemoryJournals) {
    command
        .arg("--ro-bind")
        .arg(&journals.dir)
        .arg(&journals.dir);
    if journals.linked != journals.dir {
        command
            .arg("--ro-bind")
            .arg(&journals.dir)
            .arg(&journals.linked);
    }
}

/// The Seatbelt rule letting a command read the journals directory `quoted`
/// and write none of it. Seatbelt matches the resolved path, so the canonical
/// one covers every way of reaching it.
#[cfg(any(test, target_os = "macos"))]
pub(super) fn memory_journals_rule(quoted: &str) -> String {
    format!("(allow file-read* (subpath {quoted}))(deny file-write* (subpath {quoted}))")
}

#[cfg(test)]
#[path = "confine_protected_tests.rs"]
mod tests;
