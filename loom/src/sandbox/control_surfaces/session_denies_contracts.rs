//! The write denies a stage session gets for its stage's contract files and
//! harness paths. The Contract session writes those files; the stage session
//! has no reason to, before or after the freeze.
//!
//! | Writer | Path | Held by |
//! | --- | --- | --- |
//! | File tools of the stage session and its subagents | every contract file; a harness entry that is a literal file or `<literal directory>/**` | an `Edit` rule, whether or not the path exists |
//! | Bash of the same sessions, and what it runs | the same paths, when they exist at the spawn | a `denyWrite` entry |
//! | Bash, for a path missing at the spawn | not held here | the commit guard |
//! | Any writer, through any other harness glob (`tests/**/fixtures/*.json`) | not held here | the commit guard |
//! | Any writer, where no rule can name the path literally: a glob or bracket character in it or in the working directory (`app/[id]/page.test.ts`) | not held here | the commit guard |
//! | A harness entry naming the whole worktree (`.`) | not held here | nothing: as a glob it matches no file |
//! | Codex and agy units, after the freeze | not held here: the native boundary protects plain worktree entry names only | the commit guard |
//! | Codex and agy units, before the writer's freeze request | not held here | nothing: the freeze binds the bytes it finds |
//!
//! A missing path gets no `denyWrite` entry because the Linux runtime mounts
//! an empty read-only file or directory over it in the shared worktree, where
//! the contract session must create the file and implementers the directory.
//!
//! The denies are fixed at the spawn, from the stage record and the disk as
//! they are then: the first session of a stage finds few of the files, a
//! session spawned after the freeze finds every contract file, and a path the
//! record names later is unknown to a running session.

use anyhow::{anyhow, Context, Result};
use std::collections::BTreeMap;
use std::path::Path;

use super::{SessionDenies, GLOB_CHARS};
use crate::models::dispute::strip_control;
use crate::verify::contracts::{normalize, store::validate_relative};

/// What a stage's session may not write: relative to the stage's working directory.
pub(crate) struct ContractPaths<'a> {
    /// `.` when the stage declares none.
    pub working_dir: &'a str,
    /// The `file` of each contract.
    pub contract_files: &'a [String],
    /// The stage's `harness` globs.
    pub harness: &'a [String],
}

impl Default for ContractPaths<'_> {
    fn default() -> Self {
        Self {
            working_dir: ".",
            contract_files: &[],
            harness: &[],
        }
    }
}

/// Add the write denies of a stage's contract files and harness paths to `denies`.
///
/// Every path comes from the plan, so one that is empty, absolute or holds `..`
/// refuses the spawn, and the error carries no control character. A path inside
/// the worktree that no rule can name is left out.
pub(crate) fn deny_contract_paths(
    denies: &mut SessionDenies,
    worktree: &Path,
    paths: &ContractPaths,
) -> Result<()> {
    add_denies(denies, worktree, paths)
        .map_err(|error| anyhow!(strip_control(&format!("{error:#}"), &[])))
}

fn add_denies(denies: &mut SessionDenies, worktree: &Path, paths: &ContractPaths) -> Result<()> {
    if paths.contract_files.is_empty() && paths.harness.is_empty() {
        return Ok(());
    }
    let dir = normalize(paths.working_dir);
    if !dir.is_empty() {
        plain(&dir).context("the stage's working directory")?;
    }
    // Path to whether it names a directory. The order of the map puts an
    // ancestor ahead of what it holds, so `deny` sees every path that covers
    // another.
    let mut held = BTreeMap::new();
    let mut hold = |entry: &str, is_dir: bool| {
        let rel = Path::new(&dir).join(entry);
        if !rel.to_string_lossy().contains(GLOB_CHARS) {
            *held.entry(worktree.join(rel)).or_insert(is_dir) |= is_dir;
        }
    };
    for raw in paths.harness {
        let entry = normalize(raw);
        // `.` names the whole worktree, which the session must write.
        if entry.is_empty() && !raw.is_empty() {
            continue;
        }
        let entry = plain(&entry).context("a harness entry")?;
        match entry.strip_suffix("/**") {
            Some(dir) => hold(dir, true),
            None => hold(entry, false),
        }
    }
    for file in paths.contract_files {
        hold(plain(&normalize(file)).context("a contract file")?, false);
    }
    for (path, is_dir) in held {
        deny(denies, &path, is_dir)?;
    }
    Ok(())
}

fn plain(path: &str) -> Result<&str> {
    validate_relative(path).map(|()| path)
}

/// Deny `path` to the file tools, and to Bash when it exists and no denied
/// directory holds it: bubblewrap cannot create a mount point beneath a
/// read-only bind, and then starts no command at all.
fn deny(denies: &mut SessionDenies, path: &Path, dir: bool) -> Result<()> {
    let covered = denies.deny_write.iter().any(|held| path.starts_with(held));
    if covered || path.symlink_metadata().is_err() {
        denies.absolute_edit(path, dir)
    } else {
        denies.absolute(path, dir)
    }
}
