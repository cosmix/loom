//! Regenerated trees, stored under the work directory and keyed by the merge
//! they resolve.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};

use crate::git::runner::run_git_bool;

const STORE_DIR: &str = "regenerated-merges";
const SWEEP_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The merge an outcome belongs to: the full commit ids of the target and
/// branch tips, and the conflict tree `git merge-tree` wrote for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct StoreKey<'a> {
    pub(super) target: &'a str,
    pub(super) branch: &'a str,
    pub(super) conflict: &'a str,
}

/// What the store holds for one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum StoredOutcome {
    /// The regenerated tree id.
    Resolved { tree: String },
    /// The attempt failed; the merge goes to a resolver.
    Failed,
}

/// Whether `repo` still holds the tree object `tree`: a stored tree may have
/// been pruned.
pub(super) fn tree_exists(repo: &Path, tree: &str) -> bool {
    run_git_bool(&["cat-file", "-e", &format!("{tree}^{{tree}}")], repo)
}

/// The outcome stored for exactly `key`; `None` for a miss or any read error.
pub(super) fn lookup(work_dir: &Path, key: StoreKey<'_>) -> Option<StoredOutcome> {
    let path = entry_path(&work_dir.join(STORE_DIR), key)?;
    parse(&fs::read_to_string(path).ok()?)
}

/// Store `outcome` for `key`, replacing any earlier one.
pub(super) fn record(work_dir: &Path, key: StoreKey<'_>, outcome: &StoredOutcome) -> Result<()> {
    let dir = work_dir.join(STORE_DIR);
    let path = entry_path(&dir, key).context("invalid regenerated merge store key")?;
    fs::create_dir_all(&dir)?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, render(outcome))?;
    fs::rename(&temp, &path)?;
    sweep(&dir, &path);
    Ok(())
}

fn entry_path(dir: &Path, key: StoreKey<'_>) -> Option<PathBuf> {
    let StoreKey {
        target,
        branch,
        conflict,
    } = key;
    let valid = [target, branch, conflict].into_iter().all(|id| {
        !id.is_empty()
            && id
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    valid.then(|| dir.join(format!("{target}-{branch}-{conflict}")))
}

fn parse(entry: &str) -> Option<StoredOutcome> {
    if entry == "failed\n" {
        return Some(StoredOutcome::Failed);
    }
    let tree = entry.strip_prefix("resolved ")?.strip_suffix('\n')?;
    if !matches!(tree.len(), 40 | 64) || !tree.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(StoredOutcome::Resolved {
        tree: tree.to_owned(),
    })
}

fn render(outcome: &StoredOutcome) -> String {
    match outcome {
        StoredOutcome::Resolved { tree } => format!("resolved {tree}\n"),
        StoredOutcome::Failed => "failed\n".to_owned(),
    }
}

fn sweep(dir: &Path, written: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        if path == written || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let age = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|mtime| now.duration_since(mtime).ok());
        if age.is_some_and(|age| age > SWEEP_AGE) {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests;
