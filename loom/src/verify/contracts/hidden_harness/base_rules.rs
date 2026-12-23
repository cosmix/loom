//! What the ignore rules of the stage base alone would ignore.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::{as_path, is_dir, nul_separated, Recorded};
use crate::git::changes::read_only;
use crate::git::runner::run_git_pinned;
use crate::git::worktree::WorktreeGit;

/// The path to judge `path` by when a directory in the list is a nested
/// repository: it is ignored when a file in it is.
pub(super) fn in_repository(path: &[u8]) -> Vec<u8> {
    match is_dir(path) {
        true => [path, b".git"].concat(),
        false => path.to_vec(),
    }
}

/// The path to judge the directory `path` itself by. The name goes without its
/// slash: with one, a rule for its contents (`dir/*`) matches it as well.
pub(super) fn itself(path: &[u8]) -> Vec<u8> {
    path.strip_suffix(b"/").unwrap_or(path).to_vec()
}

/// Those of `paths` the `.gitignore` files of `base_tree` ignore, each judged by
/// its `probe`. git judges them in a repository of loom's own that holds those
/// files and empty directories alone, so no file, index or configuration of a
/// session has a say.
pub(super) fn ignored_by_base(
    repo: &WorktreeGit,
    base_tree: &[Recorded],
    paths: &BTreeSet<Vec<u8>>,
    probe: fn(&[u8]) -> Vec<u8>,
) -> Result<BTreeSet<Vec<u8>>> {
    if paths.is_empty() {
        return Ok(BTreeSet::new());
    }
    let dir = tempfile::tempdir().context("cannot create a directory for the base's rules")?;
    // A rule that ends in a slash matches a directory that exists.
    for path in paths.iter().filter(|path| is_dir(path)) {
        fs::create_dir_all(dir.path().join(as_path(path)))
            .context("cannot create a directory to judge by the base's rules")?;
    }
    lay_rules(repo, base_tree, paths, dir.path())?;
    let init = run_git_pinned(&["init", "-q", "--template="], None, dir.path())?;
    if !init.status.success() {
        bail!(
            "cannot create a repository for the base's ignore rules: {}",
            String::from_utf8_lossy(&init.stderr).trim()
        );
    }
    let ignored = judge(dir.path(), paths.iter().map(|path| probe(path)))?;
    let paths = paths.iter().filter(|path| ignored.contains(&probe(path)));
    Ok(paths.cloned().collect())
}

/// Write the `.gitignore` files `base_tree` holds above `paths` beneath `dir`.
/// git reads none that is not a regular file, nor one whose name a directory
/// has by now. The rest of the base is left out: one of its directories may be
/// a file by now.
fn lay_rules(
    repo: &WorktreeGit,
    base_tree: &[Recorded],
    paths: &BTreeSet<Vec<u8>>,
    dir: &Path,
) -> Result<()> {
    let above: BTreeSet<PathBuf> = paths
        .iter()
        .flat_map(|path| as_path(path).ancestors().skip(1))
        .map(|dir| dir.join(".gitignore"))
        .collect();
    for entry in base_tree {
        let path = as_path(&entry.path);
        if !entry.mode.starts_with("100") || !above.contains(path) {
            continue;
        }
        let target = dir.join(path);
        if target.is_dir() {
            continue;
        }
        let mut rules = read_only(repo, &["cat-file", "blob", &entry.id])?;
        // The listing never ignores a `.gitignore` for its own name
        // (`WORKTREE_EXCLUDES`). The last rule of the deepest file wins.
        rules.extend_from_slice(b"\n!.gitignore\n");
        fs::create_dir_all(target.parent().unwrap_or(dir))?;
        fs::write(&target, rules).context("cannot write the base's ignore rules")?;
    }
    Ok(())
}

/// Those of `probes` that the repository at `dir` ignores.
fn judge(dir: &Path, probes: impl Iterator<Item = Vec<u8>>) -> Result<BTreeSet<Vec<u8>>> {
    let mut input = tempfile::tempfile().context("cannot create the list of hidden files")?;
    let mut list = Vec::new();
    for probe in probes {
        // git reads each name as a pathspec, where a leading `:` has a meaning.
        list.extend(b"./");
        list.extend(probe);
        list.push(0);
    }
    input.write_all(&list)?;
    input.rewind()?;
    // An operator's own ignore file is no rule of the base.
    let args = [
        "-c",
        "core.excludesFile=/dev/null",
        "check-ignore",
        "--no-index",
        "-z",
        "--stdin",
    ];
    let output = run_git_pinned(&args, Some(input), dir)?;
    // 1: none is ignored.
    if !matches!(output.status.code(), Some(0 | 1)) {
        bail!(
            "git check-ignore failed over the base's ignore rules: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(nul_separated(&output.stdout)
        .filter_map(|path| path.strip_prefix(b"./"))
        .map(<[u8]>::to_vec)
        .collect())
}
