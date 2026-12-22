//! A merge whose only conflict is the generated knowledge `INDEX.md` lands
//! without a resolver session: the index is regenerated from the merged
//! tree's own knowledge files.
//!
//! Everything is read from the two merged revisions and the conflict tree,
//! never from the operator's checkout or config: the knowledge root is the one
//! `<r>/loom/knowledge` tree both revisions hold, and topic bytes are raw blobs
//! read with `git cat-file`, so `.gitattributes` filters (`ident`, `eol`)
//! never touch the generator's input. The only writes are content-addressed
//! objects and a private index inside a temporary directory, so concurrent
//! calls need no lock.

use anyhow::{bail, ensure, Context, Result};
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;

use super::tree::{merge_tree_with_messages, TreeMerge};
use crate::fs::docs_root::DocsRoot;
use crate::fs::knowledge::index::generate_index;
use crate::fs::knowledge::read::MAX_KNOWLEDGE_FILE_BYTES;
use crate::fs::knowledge::{KnowledgeFile, INDEX_FILENAME};
use crate::git::runner::{
    run_git_checked, run_git_checked_bytes, run_git_with_env, BatchObject, CatFileBatch,
};

const TREE_MODE: &str = "040000";

/// [`super::tree::merge_tree`], with a conflict confined to `<r>/loom/knowledge/INDEX.md`
/// resolved by regenerating the index over the conflict tree's knowledge
/// files. Every other outcome, and every failure while resolving, comes back
/// exactly as [`super::tree::merge_tree`] reported it.
pub fn merge_tree_resolving_index(repo: &Path, target: &str, branch: &str) -> Result<TreeMerge> {
    Ok(merge_resolving_index(repo, target, branch)?.0)
}

/// [`merge_tree_resolving_index`], keeping the flag of
/// [`merge_tree_with_messages`]: a conflict the paths do not carry is left.
pub(super) fn merge_resolving_index(
    repo: &Path,
    target: &str,
    branch: &str,
) -> Result<(TreeMerge, bool)> {
    let (merged, unlisted) = merge_tree_with_messages(repo, target, branch)?;
    let TreeMerge::Conflict { tree, paths } = &merged else {
        return Ok((merged, unlisted));
    };
    let [path] = paths.as_slice() else {
        return Ok((merged, unlisted));
    };
    let Some(root) = index_root(path).filter(|_| !unlisted) else {
        return Ok((merged, unlisted));
    };
    match resolve(repo, [target, branch], tree, root, path) {
        Ok(resolved) => Ok((TreeMerge::Clean { tree: resolved }, false)),
        Err(error) => {
            // Debug: a persistent cause repeats on every daemon tick, and the
            // resolver session the conflict starts handles it.
            tracing::debug!(
                target_rev = target,
                branch,
                error = %format!("{error:#}"),
                "knowledge INDEX.md conflict left to a resolver"
            );
            Ok((merged, false))
        }
    }
}

/// `<r>` when `path` is exactly `<r>/loom/knowledge/INDEX.md` for a valid
/// docs root `<r>`.
fn index_root(path: &str) -> Option<&str> {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        [root, "loom", "knowledge", INDEX_FILENAME] if DocsRoot::parse(root).is_ok() => Some(root),
        _ => None,
    }
}

/// The tree id of the conflict tree with `index` replaced by the regenerated
/// index. Fails when the revisions disagree on the knowledge root or on the
/// index file, or when anything cannot be read or written.
fn resolve(
    repo: &Path,
    revisions: [&str; 2],
    tree: &str,
    root: &str,
    index: &str,
) -> Result<String> {
    let mut modes = Vec::with_capacity(2);
    for rev in revisions {
        let found = revision_root(repo, rev)?;
        ensure!(
            found == root,
            "{rev} keeps its knowledge in {found}, the conflict is in {root}"
        );
        modes.push(regular_mode(repo, rev, index)?);
    }
    ensure!(
        modes[0] == modes[1],
        "{index} changes mode between the merged revisions"
    );
    let scratch = TempDir::new().context("create a scratch directory")?;
    let knowledge = scratch.path().join("knowledge");
    let mode = materialise(repo, tree, root, &knowledge)?;
    let generated = scratch.path().join(INDEX_FILENAME);
    fs::write(&generated, generate_index(&knowledge)?).context("write the generated index")?;
    let blob = run_git_checked(
        &["hash-object", "-w", "--no-filters", "--", utf8(&generated)?],
        repo,
    )?;
    replace_entry(repo, scratch.path(), tree, [&mode, &blob, index])
}

/// The one docs root `rev` holds a `loom/knowledge` tree under, found the way
/// the checkout scan finds it, applied to the revision.
fn revision_root(repo: &Path, rev: &str) -> Result<String> {
    let candidates: Vec<String> = ls_tree(repo, &[rev])?
        .into_iter()
        .filter(|entry| entry.mode == TREE_MODE && DocsRoot::parse(&entry.path).is_ok())
        .map(|entry| format!("{}/loom/knowledge", entry.path))
        .collect();
    ensure!(!candidates.is_empty(), "{rev} holds no knowledge tree");
    let mut args = vec![rev, "--"];
    args.extend(candidates.iter().map(String::as_str));
    // A `<d>/loom/knowledge` entry exists only when `<d>/loom` is a tree too.
    let mut roots: Vec<String> = ls_tree(repo, &args)?
        .into_iter()
        .filter(|entry| entry.mode == TREE_MODE && candidates.contains(&entry.path))
        .filter_map(|entry| Some(entry.path.strip_suffix("/loom/knowledge")?.to_owned()))
        .collect();
    match roots.as_slice() {
        [_] => Ok(roots.remove(0)),
        [] => bail!("{rev} holds no knowledge tree"),
        _ => bail!("{rev} holds more than one knowledge tree: {roots:?}"),
    }
}

/// The mode of `path` in `rev`, which must be a regular file.
fn regular_mode(repo: &Path, rev: &str, path: &str) -> Result<String> {
    let found = ls_tree(repo, &[rev, "--", path])?;
    match found.as_slice() {
        [entry] if entry.path == path && is_regular(&entry.mode) => Ok(entry.mode.clone()),
        _ => bail!("{path} is not a regular file in {rev}"),
    }
}

/// Write every file of `tree`'s `<root>/loom/knowledge` that `generate_index`
/// reads into `out` from its raw blob; returns the mode of the conflict
/// tree's `INDEX.md`. Symlinks and gitlinks stay out, as the generator skips
/// them on disk; a blob over the generator's read bound fails here.
fn materialise(repo: &Path, tree: &str, root: &str, out: &Path) -> Result<String> {
    let prefix = format!("{root}/loom/knowledge/");
    let listing = ls_tree(repo, &["-r", tree, "--", &prefix])?;
    fs::create_dir_all(out).context("create the knowledge directory")?;
    let mut blobs = CatFileBatch::start(repo, MAX_KNOWLEDGE_FILE_BYTES as u64)?;
    let mut index_mode = None;
    for entry in &listing {
        let Some(relative) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        if relative == INDEX_FILENAME {
            index_mode = Some(entry.mode.clone());
            continue;
        }
        if !is_regular(&entry.mode) || !is_index_input(relative) {
            continue;
        }
        let bytes = match blobs.read(&entry.oid)? {
            BatchObject::Blob(bytes) => bytes,
            other => bail!("{}: {other:?}", entry.path),
        };
        write_new(&out.join(relative), &bytes)?;
    }
    let mode = index_mode.context("the conflict tree holds no INDEX.md")?;
    ensure!(
        is_regular(&mode),
        "the conflict tree's INDEX.md is not a file"
    );
    Ok(mode)
}

/// Whether `generate_index` reads `relative`: a tier-1 file, or a visible
/// `.md` file directly inside a category directory.
fn is_index_input(relative: &str) -> bool {
    let parts: Vec<&str> = relative.split('/').collect();
    match parts.as_slice() {
        [name] => KnowledgeFile::from_filename(name).is_some(),
        [dir, name] => {
            KnowledgeFile::all()
                .iter()
                .any(|file| file.dir_name() == *dir)
                && name.ends_with(".md")
                && !name.starts_with('.')
        }
        _ => false,
    }
}

/// Create `path` and its parent; refuses an existing file, so two tree
/// entries that one filesystem folds to the same name fail the resolution.
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("materialised path has no parent")?;
    fs::create_dir_all(parent).context("create a category directory")?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .with_context(|| format!("write {}", path.display()))
}

/// `tree` with the entry at `path` replaced by the blob, written through a
/// private index inside `scratch`.
fn replace_entry(
    repo: &Path,
    scratch: &Path,
    tree: &str,
    [mode, blob, path]: [&str; 3],
) -> Result<String> {
    let index = scratch.join("index");
    ensure!(
        index.is_absolute(),
        "the private index path is not absolute"
    );
    let env = [("GIT_INDEX_FILE", index.as_os_str())];
    index_git(repo, &["read-tree", tree], &env)?;
    let cacheinfo = format!("{mode},{blob},{path}");
    index_git(repo, &["update-index", "--cacheinfo", &cacheinfo], &env)?;
    let resolved = index_git(repo, &["write-tree"], &env)?;
    ensure_only_index_differs(repo, tree, &resolved, path)?;
    Ok(resolved)
}

/// `write-tree` drops empty subtrees, which no checkout or index can hold. The
/// resolved tree must differ from `tree` in the index entry alone, so the
/// only changed paths are `index_path` and the trees on its way down; anything
/// else leaves the conflict to a resolver.
fn ensure_only_index_differs(
    repo: &Path,
    tree: &str,
    resolved: &str,
    index_path: &str,
) -> Result<()> {
    let changed = run_git_checked(
        &["diff-tree", "-r", "-t", "--name-only", tree, resolved],
        repo,
    )?;
    for path in changed.lines() {
        let on_the_way = index_path
            .strip_prefix(path)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        ensure!(on_the_way, "the resolved tree also changes {path}");
    }
    Ok(())
}

/// A git command against the private index `env` names; trimmed stdout.
/// `core.splitIndex=false` keeps git from writing a shared index file into the
/// repository's git directory, which would outlive the temporary index.
pub(super) fn index_git(repo: &Path, args: &[&str], env: &[(&str, &OsStr)]) -> Result<String> {
    let mut argv = vec!["-c", "core.splitIndex=false"];
    argv.extend_from_slice(args);
    let output = run_git_with_env(&argv, env, repo)?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn is_regular(mode: &str) -> bool {
    matches!(mode, "100644" | "100755")
}

fn utf8(path: &Path) -> Result<&str> {
    path.to_str().context("non-UTF-8 temporary path")
}

/// One `ls-tree` entry, its path relative to the repository root.
struct TreeEntry {
    mode: String,
    oid: String,
    path: String,
}

/// `git ls-tree --full-tree -z <args>`. Names that are not UTF-8 are dropped:
/// no docs root, knowledge file or index name can be one, and the generator
/// skips such names on disk.
fn ls_tree(repo: &Path, args: &[&str]) -> Result<Vec<TreeEntry>> {
    let mut argv = vec!["ls-tree", "--full-tree", "-z"];
    argv.extend_from_slice(args);
    let stdout = run_git_checked_bytes(&argv, repo)?;
    let mut found = Vec::new();
    for record in stdout.split(|byte| *byte == 0).filter(|r| !r.is_empty()) {
        let Ok(record) = std::str::from_utf8(record) else {
            continue;
        };
        let (meta, path) = record.split_once('\t').context("malformed ls-tree entry")?;
        let mut fields = meta.split(' ');
        let (Some(mode), Some(_kind), Some(oid)) = (fields.next(), fields.next(), fields.next())
        else {
            bail!("malformed ls-tree entry: {record}");
        };
        found.push(TreeEntry {
            mode: mode.to_owned(),
            oid: oid.to_owned(),
            path: path.to_owned(),
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
