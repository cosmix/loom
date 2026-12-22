//! Merge-base evidence for review coverage (DESIGN D12). A change fingerprint
//! hashes its merge base, so merging the target branch can change the
//! fingerprint while leaving the reviewed files byte for byte the same.
//!
//! After a base move, [`super::coverage`] applies the rules per path against
//! the last usable round that reviewed it. A change stays covered when:
//!
//! - the stage still changes the path at the reviewed digest and the target
//!   branch left it alone between the two bases.
//! - the stage no longer changes the path and the target branch changed it
//!   between the two bases, with the new base holding the reviewed digest.
//!
//! Reviewed bytes kept over a target-branch change to the same path are due
//! because landing them would revert the target's work. The rules also apply
//! to generated files and protected Markdown. Coverage exempts unprotected
//! prose via [`super::prose::is_prose`].
//!
//! The evidence comes from committed objects read through git pinned to the
//! stage's registered git directory.

use anyhow::{ensure, Context, Result};
use std::collections::BTreeMap;

use super::coverage::MovedBase;
use super::fingerprint::{ChangeFingerprint, MAX_REVIEW_FILE_BYTES};
use super::store::ReviewRound;
use crate::git::changes::{changed_names, read_only, DiffNames};
use crate::git::worktree::WorktreeGit;
use crate::utils::text::single_line;

/// Whether both bases are recorded and the current base differs from the round's.
pub(super) fn moved(round: &ReviewRound, current: &ChangeFingerprint) -> bool {
    !round.base.is_empty() && !current.base.is_empty() && round.base != current.base
}

pub(super) fn moved_base(
    repo: &WorktreeGit,
    old: &str,
    new: &str,
    held_paths: &[String],
) -> Result<MovedBase> {
    let (old, new) = (object_id(old)?, object_id(new)?);
    let range = DiffNames {
        from: old,
        to: Some(new),
        filter: None,
        all_submodules: false,
        pathspecs: &[],
    };
    let between = changed_names(repo, &range)?;
    let mut held = BTreeMap::new();
    for path in held_paths.iter().filter(|path| between.contains(*path)) {
        held.insert(path.clone(), committed_digest(repo, new, path)?);
    }
    Ok(MovedBase { between, held })
}

/// The digest [`super::fingerprint::fingerprint_from`] would give `path` as
/// `commit` holds it: `deleted` when absent, the sha256 of a regular file's
/// blob, and `None` for anything no worktree read yields the same way (a
/// symlink, a submodule, a directory, a blob over the size limit).
fn committed_digest(repo: &WorktreeGit, commit: &str, path: &str) -> Result<Option<String>> {
    // Without --literal-pathspecs git reads a leading `:` as pathspec magic,
    // and a file it then fails to list would look deleted.
    let listed = read_only(
        repo,
        &[
            "--literal-pathspecs",
            "ls-tree",
            "-z",
            "-l",
            "--full-tree",
            commit,
            "--",
            path,
        ],
    )?;
    let Some(entry) = listed
        .split(|byte| *byte == 0)
        .filter_map(|entry| std::str::from_utf8(entry).ok())
        .find_map(|entry| entry.split_once('\t').filter(|(_, name)| *name == path))
    else {
        return Ok(Some("deleted".to_string()));
    };
    let fields: Vec<&str> = entry.0.split_whitespace().collect();
    let [mode, "blob", oid, size] = fields[..] else {
        return Ok(None);
    };
    let regular = matches!(mode, "100644" | "100755");
    let size: usize = size
        .parse()
        .with_context(|| format!("git listed a non-numeric size for {path} in {commit}"))?;
    if !regular || size > MAX_REVIEW_FILE_BYTES {
        return Ok(None);
    }
    let blob = read_only(repo, &["cat-file", "blob", oid])?;
    Ok(Some(crate::utils::sha256_hex(&blob)))
}

/// `base` when it is a full hexadecimal object id, so it can never reach git
/// as an option or a revision expression.
fn object_id(base: &str) -> Result<&str> {
    ensure!(
        matches!(base.len(), 40 | 64) && base.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "the merge base {:?} is no full object id",
        single_line(base)
    );
    Ok(base)
}
