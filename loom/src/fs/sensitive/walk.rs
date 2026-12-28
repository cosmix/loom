//! The bounded walk that lists a tree's existing sensitive files, for the
//! layers that close them by path: the worker boundaries
//! (`native_worker::boundary`) and the planning sandbox
//! (`plan_session::sandbox`).
//!
//! A file below a directory of [`SKIPPED_DIRS`] or past a bound of [`LIMITS`]
//! is not listed; a bound that was reached is logged. The stage worktrees of
//! [`WORKTREES_DIR`] are the exception, walked after the main tree with an
//! equal share each of the entries it left.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs::DirEntry;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use super::{is_sensitive_name, is_system_target, SensitiveFiles};

/// Holds one worktree per stage. The one directly in the launch's root is
/// walked, each stage in it as a root of its own, unless the root is itself
/// inside such a directory.
const WORKTREES_DIR: &str = ".worktrees";

/// Directory names the walk never enters, at any depth: version control and
/// loom state, nested worktree directories, installed packages and build caches.
/// Kept apart from the lists of the source graph and the project scan, which
/// also leave out places a real `.env` is copied to (`dist`, `build`).
const SKIPPED_DIRS: [&str; 8] = [
    ".git",
    ".loom",
    WORKTREES_DIR,
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
];

/// What one walk may cost. The walk is breadth first, so a bound leaves out
/// the files farthest from the root.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    /// Directory entries read.
    pub(super) entries: usize,
    /// Directory levels below the root that are listed.
    pub(super) depth: usize,
    /// Files listed: a worker launch passes each as an argument of the
    /// launcher (or a filter of the profile, itself one argument), whose total
    /// size the kernel bounds, and a settings file holds each as an entry.
    pub(super) files: usize,
}

pub(super) const LIMITS: Limits = Limits {
    entries: 200_000,
    depth: 24,
    files: 500,
};

/// The bounds of a walk made inside a hook, on a single tool call.
const NEAR_ENTRIES: usize = 5_000;
const NEAR_DEPTH: usize = 5;

/// Whether a file the walk found counts.
type Keep<'a> = &'a dyn Fn(&Path) -> bool;

/// The files found, and why the list may be incomplete.
#[derive(Default)]
pub(super) struct Found {
    pub(super) files: Vec<PathBuf>,
    pub(super) gap: Option<String>,
}

impl Found {
    fn note_gap(&mut self, reason: impl FnOnce() -> String) {
        self.gap.get_or_insert_with(reason);
    }
}

/// What a symlink pointing out of the root contributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkReach {
    /// Nothing: a boundary that exposes the root alone cannot open the target.
    WithinRoot,
    /// The target too: a sandbox that leaves the host readable can open it.
    Anywhere,
}

/// The existing sensitive files of the canonical `root`, each as a canonical
/// path. A walk that was cut short is logged and the caller goes on: a huge
/// repository must not lose its sessions and workers.
pub(crate) fn sensitive_files(
    root: &Path,
    policy: &SensitiveFiles,
    reach: LinkReach,
) -> Vec<PathBuf> {
    let found = find(root, policy, reach, LIMITS);
    if let Some(gap) = &found.gap {
        tracing::warn!(
            "sensitive files below {} may stay readable: {gap}",
            root.display()
        );
    }
    found.files
}

/// Up to `files` sensitive files near the top of the canonical `root`, by the
/// built-in names alone, that `keep` accepts. Silent, and empty when a bound
/// was reached before one was found.
pub(crate) fn sensitive_files_near(
    root: &Path,
    reach: LinkReach,
    files: usize,
    keep: Keep,
) -> Vec<PathBuf> {
    let limits = Limits {
        entries: NEAR_ENTRIES,
        depth: NEAR_DEPTH,
        files,
    };
    let policy = SensitiveFiles::with_allow(&[]);
    find_where(root, &policy, reach, limits, keep).files
}

/// Walks `root` breadth first without following a link. Ignore files are not
/// consulted: a `.env` is normally ignored.
pub(super) fn find(
    root: &Path,
    policy: &SensitiveFiles,
    reach: LinkReach,
    limits: Limits,
) -> Found {
    find_where(root, policy, reach, limits, &|_| true)
}

fn find_where(
    root: &Path,
    policy: &SensitiveFiles,
    reach: LinkReach,
    limits: Limits,
    keep: Keep,
) -> Found {
    let mut walk = Walk {
        keep,
        root,
        policy,
        reach,
        limits,
        queue: VecDeque::new(),
        seen: 0,
        cap: limits.entries,
        worktrees: None,
        stages: Vec::new(),
        found: Found::default(),
    };
    if walk.tree(root.to_path_buf()).is_continue() {
        walk.stage_trees();
    }
    walk.found
}

struct Walk<'a> {
    root: &'a Path,
    policy: &'a SensitiveFiles,
    keep: Keep<'a>,
    reach: LinkReach,
    limits: Limits,
    /// Directories still to list, each with its depth below the tree's top.
    queue: VecDeque<(PathBuf, usize)>,
    seen: usize,
    /// The count of `seen` at which the current tree stops.
    cap: usize,
    /// The root's worktree directory, once the walk has met it.
    worktrees: Option<PathBuf>,
    /// The stage worktrees in it, walked one by one.
    stages: Vec<PathBuf>,
    found: Found,
}

impl Walk<'_> {
    /// Walks below `top` breadth first; breaks when a bound stops it.
    fn tree(&mut self, top: PathBuf) -> ControlFlow<()> {
        self.queue = VecDeque::from([(top, 0)]);
        while let Some((dir, depth)) = self.queue.pop_front() {
            self.list(&dir, depth)?;
        }
        ControlFlow::Continue(())
    }

    /// Walks each stage worktree. A share of the remaining entries per stage
    /// keeps a huge one from leaving the others unlisted.
    fn stage_trees(&mut self) {
        let Some(dir) = self.worktrees.clone() else {
            return;
        };
        if self.list(&dir, 0).is_break() {
            return;
        }
        let mut stages = std::mem::take(&mut self.stages);
        stages.sort();
        let count = stages.len();
        for (at, stage) in stages.into_iter().enumerate() {
            let left = self.limits.entries.saturating_sub(self.seen);
            self.cap = self.seen + left / (count - at);
            // A used-up share ends this stage alone, and is noted as a gap.
            let _ = self.tree(stage);
        }
    }

    /// Visits each entry of `dir`. A directory that cannot be read is a gap:
    /// a worker of the same user could make it readable again.
    fn list(&mut self, dir: &Path, depth: usize) -> ControlFlow<()> {
        let visited = std::fs::read_dir(dir).and_then(|entries| {
            for entry in entries {
                if self.visit(&entry?, depth)?.is_break() {
                    return Ok(ControlFlow::Break(()));
                }
            }
            Ok(ControlFlow::Continue(()))
        });
        visited.unwrap_or_else(|error| {
            if error.kind() != ErrorKind::NotFound {
                self.found
                    .note_gap(|| format!("cannot list {}: {error}", dir.display()));
            }
            ControlFlow::Continue(())
        })
    }

    fn visit(&mut self, entry: &DirEntry, depth: usize) -> std::io::Result<ControlFlow<()>> {
        let cap = self.cap;
        if self.seen >= cap {
            self.found
                .note_gap(|| format!("a tree's walk stopped after {cap} entries in all"));
            return Ok(ControlFlow::Break(()));
        }
        self.seen += 1;
        let files = self.limits.files;
        let (path, kind) = (entry.path(), entry.file_type()?);
        if kind.is_dir() {
            self.enter(path, &entry.file_name(), depth);
            return Ok(ControlFlow::Continue(()));
        }
        let file = if kind.is_symlink() {
            self.link_target(&path)
        } else {
            // Any kind but a directory: a secret manager may serve `.env` as
            // a named pipe.
            self.policy.matches(&path).then_some(path)
        };
        let new = |file: &PathBuf| !self.found.files.contains(file) && (self.keep)(file);
        let Some(file) = file.filter(new) else {
            return Ok(ControlFlow::Continue(()));
        };
        if self.found.files.len() == files {
            self.found
                .note_gap(|| format!("only the first {files} files are listed"));
            return Ok(ControlFlow::Break(()));
        }
        self.found.files.push(file);
        Ok(ControlFlow::Continue(()))
    }

    /// Queues the directory `path` unless its name is skipped or it lies too
    /// deep.
    fn enter(&mut self, path: PathBuf, name: &OsStr, depth: usize) {
        if self.worktrees.is_some() && path.parent() == self.worktrees.as_deref() {
            self.stages.push(path);
            return;
        }
        let nested = self.root.iter().any(|part| part == WORKTREES_DIR);
        if name == WORKTREES_DIR && path.parent() == Some(self.root) && !nested {
            self.worktrees = Some(path);
            return;
        }
        if SKIPPED_DIRS.iter().any(|skipped| name == *skipped) {
            return;
        }
        if depth < self.limits.depth {
            self.queue.push_back((path, depth + 1));
            return;
        }
        self.found
            .note_gap(|| format!("{} is too deep to walk", path.display()));
    }

    /// The file to list for the symlink `link`: its resolved target, when the
    /// name of either is sensitive. The link itself is no mount point
    /// (bubblewrap refuses one) and Seatbelt judges the resolved path. None for:
    /// - a target outside the root, under [`LinkReach::WithinRoot`];
    /// - a target outside the root that is no regular file: a `.env` linked to
    ///   `/dev/null` must not close the device;
    /// - a system file outside the root ([`is_system_target`]);
    /// - a target in the state root, which the boundary hides, so that a mask
    ///   there would have no mount point;
    /// - a target the user allowed: an allowed file stays readable by any name.
    fn link_target(&self, link: &Path) -> Option<PathBuf> {
        let target = link.canonicalize().ok()?;
        let listable = match target.strip_prefix(self.root) {
            Ok(below) => !target.is_dir() && !below.starts_with(".loom/work"),
            Err(_) => {
                self.reach == LinkReach::Anywhere && target.is_file() && !is_system_target(&target)
            }
        };
        if !listable {
            return None;
        }
        if self.policy.matches(&target) {
            return Some(target);
        }
        let allowed = is_sensitive_name(&target.file_name()?.to_string_lossy());
        (!allowed && self.policy.matches(link)).then_some(target)
    }
}

#[cfg(test)]
#[path = "walk_tests.rs"]
pub(super) mod tests;
