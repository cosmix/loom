//! What a tool module may name and grant of the host: its environment without
//! the locations a confined command can write, and the seeds refused one by one.

use super::environment::tool_host_names;
use super::roots::{credential_paths, exposes_credentials, home};
use super::writable::Writable;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The host directories a tool module reads, found from a host environment.
pub(super) type Seeds = fn(&BTreeMap<String, OsString>) -> Vec<PathBuf>;

/// The host as one tool module sees it.
#[derive(Debug, Default)]
pub(super) struct Seeding {
    /// The host environment without the path entries of the tools' locations
    /// that reach a writable root (a stage session names its own caches there).
    pub(super) env: BTreeMap<String, OsString>,
    /// The existing seeds that reach a writable root or expose a credential.
    refused: Vec<PathBuf>,
}

impl Seeding {
    /// Decide on every seed `seeds` finds in `host_env`. A refused seed is
    /// neither named (`may_name`) nor granted (`granted`); the others are.
    pub(super) fn resolve(
        seeds: Seeds,
        host_env: &BTreeMap<String, OsString>,
        writable: &Writable,
    ) -> Seeding {
        let env = without_reached_entries(host_env, writable);
        let credentials = home(&env)
            .as_deref()
            .map(credential_paths)
            .unwrap_or_default();
        let refused = seeds(&env)
            .into_iter()
            .filter(|seed| writable.reached_by(seed) || exposes_credentials(seed, &credentials))
            .collect();
        Seeding { env, refused }
    }

    /// Whether a variable may name `dir`: no refused seed is or lies below it.
    pub(super) fn may_name(&self, dir: &Path) -> bool {
        !self.refused.iter().any(|seed| seed.starts_with(dir))
    }

    /// The seeds a confined command may read.
    pub(super) fn granted(&self, seeds: Seeds) -> impl Iterator<Item = PathBuf> + '_ {
        seeds(&self.env)
            .into_iter()
            .filter(|seed| !self.refused.contains(seed))
    }
}

fn without_reached_entries(
    host_env: &BTreeMap<String, OsString>,
    writable: &Writable,
) -> BTreeMap<String, OsString> {
    let mut kept = host_env.clone();
    for name in tool_host_names().filter(|name| *name != "HOME") {
        let Some(value) = host_env.get(name) else {
            continue;
        };
        let (reached, free): (Vec<_>, Vec<_>) = std::env::split_paths(value)
            .partition(|path| path.is_absolute() && writable.reached_by(path));
        if reached.is_empty() {
            continue;
        }
        match std::env::join_paths(free) {
            Ok(value) if !value.is_empty() => kept.insert(name.to_string(), value),
            _ => kept.remove(name),
        };
    }
    kept
}

#[cfg(test)]
#[path = "seeding_tests.rs"]
mod tests;
