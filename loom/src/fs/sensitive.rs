//! Which project files are closed to agents.
//!
//! A file is closed when it has one of the built-in names ([`names`]) or the user listed it in `guard.sensitive_files_extra`, unless
//! `guard.sensitive_files_allow` lists it: the allow list holds the exceptions
//! to both. Every guard shares this rule, so they cannot disagree. Both lists
//! are read from the user config only: an agent can write a project file.
//!
//! `loom/src/commands/ask/payload.rs` keeps its own broader list on purpose: it
//! refuses to SEND a file to another model, where a false refusal is cheap.

mod entry;
mod names;
mod walk;

use std::path::{Path, PathBuf};

use anyhow::Result;

use self::entry::{Entry, Spelled};
use crate::user_config::{load_reporting, UserConfig};

pub(crate) use names::{in_env_family, is_plain_word, is_sensitive_name, is_system_target};
pub(crate) use walk::{sensitive_files, sensitive_files_near, LinkReach};

/// Holds one worktree per stage.
const WORKTREES_DIR: &str = ".worktrees";

/// A name inside a directory that no entry spells out: a directory is closed
/// when a file of this name in it would be.
const ANY_NAME: &str = "zq9probe";

/// The built-in names together with the user's two lists.
pub(crate) struct SensitiveFiles {
    extra: Vec<Entry>,
    allow: Vec<Entry>,
}

impl SensitiveFiles {
    /// The policy with the user config's lists. Never fails.
    pub(crate) fn load() -> Self {
        Self::of(&UserConfig::load(), |error| {
            tracing::warn!("dropping a sensitive-file glob: {error}");
        })
    }

    /// [`Self::load`] without a word on stderr, for a hook: its refusal's tag
    /// must be the first line there. A broken config leaves the built-in names,
    /// a broken glob the other entries.
    pub(crate) fn load_quietly() -> Self {
        let config = load_reporting()
            .map(|loaded| loaded.config)
            .unwrap_or_default();
        Self::of(&config, |_| {})
    }

    fn of(config: &UserConfig, dropped: impl Fn(anyhow::Error)) -> Self {
        let parse = |raw| {
            split_list(raw)
                .filter_map(|glob| Entry::parse(glob).map_err(&dropped).ok())
                .collect()
        };
        Self {
            extra: parse(config.sensitive_files_extra()),
            allow: parse(config.sensitive_files_allow()),
        }
    }

    /// Whether the file `path` is closed. Reads nothing from the filesystem.
    pub(crate) fn matches(&self, path: &Path) -> bool {
        self.names(path) && !self.allows(path)
    }

    /// Whether the built-in rule or an extra entry names `path`, allowed or not.
    pub(crate) fn names(&self, path: &Path) -> bool {
        names::is_sensitive_path(path) || self.names_extra(path)
    }

    /// Whether an extra entry names `path`, allowed or not.
    pub(crate) fn names_extra(&self, path: &Path) -> bool {
        covered(&self.extra, path)
    }

    pub(crate) fn has_extras(&self) -> bool {
        !self.extra.is_empty()
    }

    fn has_exceptions(&self) -> bool {
        !self.allow.is_empty()
    }

    /// Whether the extra list closes the files of the directory `dir`.
    pub(crate) fn closes_dir(&self, dir: &Path) -> bool {
        self.names_dir(dir) && !self.allows(&dir.join(ANY_NAME))
    }

    /// [`Self::names`] for the files of the directory `dir`.
    pub(crate) fn names_dir(&self, dir: &Path) -> bool {
        self.has_extras() && self.names_extra(&dir.join(ANY_NAME))
    }

    /// The extra glob over bare names that covers `path`.
    pub(crate) fn extra_name_glob(&self, path: &Path) -> Option<&str> {
        let path = Spelled::of(path);
        let covering = self.extra.iter().filter(|entry| entry.covers(&path));
        covering.filter_map(Entry::name_glob).next()
    }

    fn allows(&self, path: &Path) -> bool {
        covered(&self.allow, path)
    }

    /// Whether an extra entry closes everything below `dir` at any depth.
    fn closes_tree(&self, dir: &Path) -> bool {
        let inside = Spelled::of(&dir.join(ANY_NAME));
        let mut trees = self.extra.iter().filter(|entry| entry.is_directory());
        trees.any(|entry| entry.covers(&inside)) && !covers_any(&self.allow, &inside)
    }

    /// The directories outside `root` that absolute extra entries point into.
    fn places_outside(&self, root: &Path) -> Vec<PathBuf> {
        let mut places: Vec<PathBuf> = self.extra.iter().filter_map(Entry::starts_in).collect();
        places.retain(|place| !place.starts_with(root));
        places.sort();
        places.dedup();
        places
    }

    /// Whether an extra entry spells out a path through the directory `dir`.
    fn leads_into(&self, dir: &Path) -> bool {
        let dir = Spelled::of(dir);
        self.extra.iter().any(|entry| entry.leads_into(&dir))
    }
}

fn covered(entries: &[Entry], path: &Path) -> bool {
    !entries.is_empty() && covers_any(entries, &Spelled::of(path))
}

fn covers_any(entries: &[Entry], path: &Spelled) -> bool {
    entries.iter().any(|entry| entry.covers(path))
}

/// The entries of a comma-separated list.
pub(crate) fn split_list(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(',')
        .map(str::trim)
        .filter(|glob| !glob.is_empty())
}

/// Reject a list holding an invalid or match-everything glob.
pub(crate) fn check_list(raw: &str) -> Result<()> {
    split_list(raw).try_for_each(|glob| Entry::parse(glob).map(drop))
}

/// The policies tests state directly; an invalid glob is dropped.
#[cfg(test)]
impl SensitiveFiles {
    pub(crate) fn with_lists(extra: &[&str], allow: &[&str]) -> Self {
        let parse = |globs: &[&str]| {
            let entries = globs.iter().filter_map(|glob| Entry::parse(glob).ok());
            entries.collect()
        };
        Self {
            extra: parse(extra),
            allow: parse(allow),
        }
    }

    pub(crate) fn with_allow(globs: &[&str]) -> Self {
        Self::with_lists(&[], globs)
    }
}

/// A temp tree of fake files, for the tests of the layers over [`sensitive_files`].
#[cfg(test)]
pub(crate) use walk::tests::tree;

#[cfg(test)]
#[path = "sensitive_tests.rs"]
mod tests;
