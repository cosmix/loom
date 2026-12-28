//! Which directories the walk enters, and what a link contributes.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use super::super::{is_system_target, WORKTREES_DIR};
use super::{Dir, LinkReach, Reason, Walk};

/// Directory names the walk never enters, at any depth: version control and
/// loom state, which a mask would break, and nested worktree directories. The
/// worktree directory directly in the launch's root is walked, each stage in it
/// as a root of its own, unless the root is itself inside such a directory.
const STATE_DIRS: [&str; 3] = [".git", ".loom", WORKTREES_DIR];

/// Installed packages and build caches, entered for an extra entry alone.
/// Kept apart from the lists of the source graph and the project scan, which
/// also leave out places a real `.env` is copied to (`dist`, `build`).
const DEPENDENCY_DIRS: [&str; 5] = ["node_modules", "target", ".venv", "venv", "__pycache__"];

impl Walk<'_> {
    /// Queues the directory `path` below `dir` unless its name is skipped or it
    /// lies too deep. One closed as a whole is listed in place of its files.
    pub(super) fn enter(&mut self, path: PathBuf, name: &OsStr, dir: &Dir) -> ControlFlow<()> {
        if self.worktrees.is_some() && path.parent() == self.worktrees.as_deref() {
            self.stages.push(path);
            return ControlFlow::Continue(());
        }
        let nested = self.root.iter().any(|part| part == WORKTREES_DIR);
        if name == WORKTREES_DIR && path.parent() == Some(self.root) && !nested {
            self.worktrees = Some(path);
            return ControlFlow::Continue(());
        }
        // Outside, the way to the root itself is never closed: the root's own
        // walk lists what is closed in it.
        if STATE_DIRS.iter().any(|skipped| name == *skipped) || self.root.starts_with(&path) {
            return ControlFlow::Continue(());
        }
        let Some(reason) = self.reason_below(&path, name, dir.reason) else {
            self.spare.push(path);
            return ControlFlow::Continue(());
        };
        if !self.near && self.policy.closes_tree(&path) && !self.opens_a_file(&path) {
            return self.add(path);
        }
        if dir.depth < self.limits.depth {
            self.queue.push_back(Dir {
                path,
                depth: dir.depth + 1,
                reason,
            });
            return ControlFlow::Continue(());
        }
        self.found
            .note_gap(|| format!("{} is too deep to walk", path.display()));
        ControlFlow::Continue(())
    }

    /// Why to enter the directory `path`, met for `above`; `None` to skip it.
    fn reason_below(&self, path: &Path, name: &OsStr, above: Reason) -> Option<Reason> {
        let dependencies = DEPENDENCY_DIRS.iter().any(|skipped| name == *skipped);
        match above {
            Reason::Project if !dependencies => Some(Reason::Project),
            Reason::Project | Reason::Entry => {
                let led = self.policy.leads_into(path) || self.policy.closes_dir(path);
                led.then_some(Reason::Entry)
            }
            Reason::Spare | Reason::Link => Some(above),
        }
    }

    /// Whether the allow list opens a file somewhere in the closed directory
    /// `dir`, so that it cannot be closed as a whole. A bound met on the way
    /// counts as no: the directory then stays closed.
    fn opens_a_file(&mut self, dir: &Path) -> bool {
        if !self.policy.has_exceptions() {
            return false;
        }
        let mut queue = VecDeque::from([dir.to_path_buf()]);
        while let Some(dir) = queue.pop_front() {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if self.seen >= self.cap {
                    return false;
                }
                self.seen += 1;
                let path = entry.path();
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    queue.push_back(path);
                } else if !self.policy.matches(&path) {
                    return true;
                }
            }
        }
        false
    }

    /// The file to list for the symlink `link` in `dir`: its resolved target, when
    /// the name of either is sensitive. The link itself is no mount point
    /// (bubblewrap refuses one) and Seatbelt judges the resolved path. A link to
    /// a directory counts when the extra list closes the files of either; a
    /// hook's walk follows it instead. None for:
    /// - a target outside the root, under [`LinkReach::WithinRoot`];
    /// - a target outside the root that is neither a regular file nor a
    ///   directory: a `.env` linked to `/dev/null` must not close the device;
    /// - a system file outside the root ([`is_system_target`]);
    /// - a directory holding the root, which would close the whole project;
    /// - a target in the state root, which the boundary hides, so that a mask
    ///   there would have no mount point;
    /// - a target the user allowed: an allowed file stays readable by any name.
    pub(super) fn link_target(&mut self, link: &Path, dir: &Dir) -> Option<PathBuf> {
        let target = link.canonicalize().ok()?;
        let is_dir = target.is_dir();
        let listable = match target.strip_prefix(self.root) {
            Ok(below) if is_dir => !STATE_DIRS.iter().any(|state| below.starts_with(state)),
            Ok(below) => !below.starts_with(".loom/work"),
            Err(_) => {
                self.reach == LinkReach::Anywhere
                    && (is_dir || target.is_file())
                    && !is_system_target(&target)
            }
        };
        if !listable || self.root.starts_with(&target) {
            return None;
        }
        let policy = self.policy;
        let (named, closed) = if is_dir {
            (policy.names_dir(&target), policy.closes_dir(&target))
        } else {
            (policy.names(&target), policy.matches(&target))
        };
        let by_link = || match is_dir {
            true => policy.closes_dir(link),
            false => policy.matches(link),
        };
        if !closed && (named || !by_link()) {
            return None;
        }
        if !(is_dir && self.near) {
            return Some(target);
        }
        if self.reach == LinkReach::Anywhere && dir.depth < self.limits.depth {
            self.queue.push_back(Dir {
                path: link.to_path_buf(),
                depth: dir.depth + 1,
                reason: Reason::Link,
            });
        }
        None
    }
}
