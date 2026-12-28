//! The bounded walk that lists a tree's existing sensitive files, for the
//! layers that close them by path: the worker boundaries
//! (`native_worker::boundary`) and the planning sandbox
//! (`plan_session::sandbox`).
//!
//! A file below a directory of [`dirs::DEPENDENCY_DIRS`] or past a bound of
//! [`LIMITS`] is not listed; a bound that was reached is logged. An extra entry
//! that spells out a path through such a directory is followed there. The stage worktrees of
//! [`WORKTREES_DIR`] are the exception, walked after the main tree with an
//! equal share each of the entries it left.

mod dirs;

use std::collections::VecDeque;
use std::fs::DirEntry;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use super::SensitiveFiles;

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

/// The entries and depth of a walk made inside a hook, on a single tool call.
const NEAR: (usize, usize) = (5_000, 5);
/// The same when the user listed extra files: those were asked for by name, so
/// more time goes into finding them.
const NEAR_WITH_EXTRAS: (usize, usize) = (20_000, 24);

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
    /// The target too: a sandbox that leaves the host readable can open it, and
    /// what an absolute extra entry names outside the root.
    Anywhere,
}

/// Why the walk is in a directory, which decides what counts there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reason {
    /// It is part of the project.
    Project,
    /// An extra entry leads into this dependency directory: extra files count.
    Entry,
    /// What a hook's walk had time left for: extra files count.
    Spare,
    /// A closed directory met through a link: every file counts.
    Link,
}

/// A directory still to list.
struct Dir {
    path: PathBuf,
    /// Levels below the tree's top.
    depth: usize,
    reason: Reason,
}

/// The existing sensitive files of the canonical `root`, each as a canonical
/// path. A directory the extra list closes as a whole stands for its files. A walk that was cut short is logged and the caller goes on: a huge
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

/// Up to `files` sensitive files near the top of the canonical `root` that
/// `keep` accepts, a file behind a linked directory by the link's path. Silent,
/// and empty when a bound was reached before one was found.
pub(crate) fn sensitive_files_near(
    root: &Path,
    policy: &SensitiveFiles,
    reach: LinkReach,
    files: usize,
    keep: Keep,
) -> Vec<PathBuf> {
    let (entries, depth) = if policy.has_extras() {
        NEAR_WITH_EXTRAS
    } else {
        NEAR
    };
    let limits = Limits {
        entries,
        depth,
        files,
    };
    let mut walk = Walk::new(root, policy, reach, limits, keep);
    walk.near = true;
    walk.run().files
}

/// Walks `root` breadth first without following a link. Ignore files are not
/// consulted: a `.env` is normally ignored.
pub(super) fn find(
    root: &Path,
    policy: &SensitiveFiles,
    reach: LinkReach,
    limits: Limits,
) -> Found {
    Walk::new(root, policy, reach, limits, &|_| true).run()
}

struct Walk<'a> {
    root: &'a Path,
    policy: &'a SensitiveFiles,
    keep: Keep<'a>,
    reach: LinkReach,
    limits: Limits,
    /// A hook's walk: it lists the files of a closed directory one by one, and
    /// spends what is left of its bounds on the dependency directories.
    near: bool,
    queue: VecDeque<Dir>,
    /// The dependency directories no entry leads into.
    spare: Vec<PathBuf>,
    seen: usize,
    /// The count of `seen` at which the current tree stops.
    cap: usize,
    /// The root's worktree directory, once the walk has met it.
    worktrees: Option<PathBuf>,
    /// The stage worktrees in it, walked one by one.
    stages: Vec<PathBuf>,
    found: Found,
}

impl<'a> Walk<'a> {
    fn new(
        root: &'a Path,
        policy: &'a SensitiveFiles,
        reach: LinkReach,
        limits: Limits,
        keep: Keep<'a>,
    ) -> Self {
        Walk {
            root,
            policy,
            keep,
            reach,
            limits,
            near: false,
            queue: VecDeque::new(),
            spare: Vec::new(),
            seen: 0,
            cap: limits.entries,
            worktrees: None,
            stages: Vec::new(),
            found: Found::default(),
        }
    }

    fn run(mut self) -> Found {
        if self
            .tree(self.root.to_path_buf(), Reason::Project)
            .is_continue()
        {
            self.stage_trees();
        }
        if !self.near && self.reach == LinkReach::Anywhere {
            self.cap = self.limits.entries;
            for place in self.policy.places_outside(self.root) {
                let _ = self.tree(place, Reason::Entry);
            }
        }
        if self.near && self.policy.has_extras() {
            self.cap = self.limits.entries;
            for dir in std::mem::take(&mut self.spare) {
                if self.tree(dir, Reason::Spare).is_break() {
                    break;
                }
            }
        }
        self.found
    }

    /// Walks below `top` breadth first; breaks when a bound stops it.
    fn tree(&mut self, top: PathBuf, reason: Reason) -> ControlFlow<()> {
        self.queue = VecDeque::from([Dir {
            path: top,
            depth: 0,
            reason,
        }]);
        while let Some(dir) = self.queue.pop_front() {
            self.list(&dir)?;
        }
        ControlFlow::Continue(())
    }

    /// Walks each stage worktree. A share of the remaining entries per stage
    /// keeps a huge one from leaving the others unlisted.
    fn stage_trees(&mut self) {
        let Some(path) = self.worktrees.clone() else {
            return;
        };
        let dir = Dir {
            path,
            depth: 0,
            reason: Reason::Project,
        };
        if self.list(&dir).is_break() {
            return;
        }
        let mut stages = std::mem::take(&mut self.stages);
        stages.sort();
        let count = stages.len();
        for (at, stage) in stages.into_iter().enumerate() {
            let left = self.limits.entries.saturating_sub(self.seen);
            self.cap = self.seen + left / (count - at);
            // A used-up share ends this stage alone, and is noted as a gap.
            let _ = self.tree(stage, Reason::Project);
        }
    }

    /// Visits each entry of `dir`. A directory that cannot be read is a gap:
    /// a worker of the same user could make it readable again.
    fn list(&mut self, dir: &Dir) -> ControlFlow<()> {
        let visited = std::fs::read_dir(&dir.path).and_then(|entries| {
            for entry in entries {
                if self.visit(&entry?, dir)?.is_break() {
                    return Ok(ControlFlow::Break(()));
                }
            }
            Ok(ControlFlow::Continue(()))
        });
        visited.unwrap_or_else(|error| {
            if error.kind() != ErrorKind::NotFound {
                self.found
                    .note_gap(|| format!("cannot list {}: {error}", dir.path.display()));
            }
            ControlFlow::Continue(())
        })
    }

    fn visit(&mut self, entry: &DirEntry, dir: &Dir) -> std::io::Result<ControlFlow<()>> {
        let cap = self.cap;
        if self.seen >= cap {
            self.found
                .note_gap(|| format!("a tree's walk stopped after {cap} entries in all"));
            return Ok(ControlFlow::Break(()));
        }
        self.seen += 1;
        let (path, kind) = (entry.path(), entry.file_type()?);
        if kind.is_dir() {
            return Ok(self.enter(path, &entry.file_name(), dir));
        }
        let file = if kind.is_symlink() {
            self.link_target(&path, dir)
        } else {
            // Any kind but a directory: a secret manager may serve `.env` as
            // a named pipe.
            self.counts(&path, dir.reason).then_some(path)
        };
        Ok(file.map_or(ControlFlow::Continue(()), |file| self.add(file)))
    }

    /// Whether the file at `path`, met for `reason`, is one to list.
    fn counts(&self, path: &Path, reason: Reason) -> bool {
        match reason {
            Reason::Project => self.policy.matches(path),
            Reason::Entry | Reason::Spare => {
                self.policy.names_extra(path) && self.policy.matches(path)
            }
            Reason::Link => true,
        }
    }

    fn add(&mut self, file: PathBuf) -> ControlFlow<()> {
        if self.found.files.contains(&file) || !(self.keep)(&file) {
            return ControlFlow::Continue(());
        }
        let files = self.limits.files;
        if self.found.files.len() == files {
            self.found
                .note_gap(|| format!("only the first {files} files are listed"));
            return ControlFlow::Break(());
        }
        self.found.files.push(file);
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
#[path = "walk_tests.rs"]
pub(super) mod tests;
