//! Which files changed since a persisted graph was built, and re-extracting
//! them into it in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::PATCH_CAP;
use crate::context::census::attributes;
use crate::context::extract::registry;
use crate::context::graph_store::{GraphRead, ResolvedGraph};
use crate::context::refresh::{excluded, BoxedExtractor};
use crate::context::source_graph::read::read_source;
use crate::git::worktree::WorktreeGit;

/// The working tree a read is checked against.
pub(super) struct Checkout<'a> {
    pub root: &'a Path,
    /// Git pinned to `root`.
    pub git: &'a WorktreeGit,
    pub head: &'a str,
    pub generation: &'a str,
    /// Paths `git status` reports changed against HEAD.
    pub dirty: &'a BTreeMap<String, String>,
}

/// Paths whose persisted entry may not describe the working tree: those dirty
/// now, those committed since the read's revision, and those an overlay took
/// from the working tree rather than the index when it was built (no blob id
/// recorded), which a later revert leaves stale. Empty when the graph was
/// built from exactly this tree. `None` when git cannot list the commits.
pub(super) fn changed_paths(
    checkout: &Checkout<'_>,
    read: &GraphRead<'_>,
) -> Option<BTreeSet<String>> {
    let built_here = match &read.overlay {
        Some(layer) => layer.revision == checkout.head && layer.generation == checkout.generation,
        None => read.revision == checkout.head && checkout.dirty.is_empty(),
    };
    if built_here {
        return Some(BTreeSet::new());
    }
    let mut paths: BTreeSet<String> = checkout.dirty.keys().cloned().collect();
    if read.revision != checkout.head {
        paths.extend(committed_since(checkout.git, &read.revision)?);
    }
    if let Some(layer) = &read.overlay {
        paths.extend(layer.worktree_built_paths(checkout.root).cloned());
    }
    paths.retain(|path| !excluded(path));
    Some(paths)
}

/// Paths changed between `revision` and HEAD, both sides of a rename included.
fn committed_since(git: &WorktreeGit, revision: &str) -> Option<Vec<String>> {
    if revision.is_empty() {
        return None;
    }
    let args = [
        "diff",
        "--name-only",
        "--no-renames",
        "-z",
        revision,
        "HEAD",
    ];
    let output = git.run_checked(&args).ok()?;
    Some(
        output
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

/// Re-extract each of `changed` into `graph`, or leave the graph as it is when
/// there are more than [`PATCH_CAP`]; with the number left unpatched. `None`
/// when git cannot tell which paths are generated or vendored.
///
/// Enumeration leaves generated and vendored paths out of every layer, so a
/// changed path marked so leaves the graph; when a `.gitattributes` changed,
/// every file the graph holds is checked too, since the new rules may mark a
/// file that did not change. A file a changed `.gitattributes` stops marking
/// is not added: listing the whole tree is the snapshot's job, not this path's.
pub(super) fn patch(
    root: &Path,
    mut graph: ResolvedGraph,
    changed: BTreeSet<String>,
) -> Option<(ResolvedGraph, usize)> {
    if changed.is_empty() || changed.len() > PATCH_CAP {
        return Some((graph, changed.len()));
    }
    let rules_changed = changed.iter().any(|path| is_attributes_file(path));
    let mut candidates: BTreeSet<&str> = changed.iter().map(String::as_str).collect();
    if rules_changed {
        candidates.extend(graph.files.keys().map(String::as_str));
    }
    let candidates: Vec<&str> = candidates.into_iter().collect();
    let attributes = attributes(root, &candidates).ok()?;
    let marked: BTreeSet<String> = candidates
        .iter()
        .filter(|path| attributes.is_vendored_or_generated(path))
        .map(|path| path.to_string())
        .collect();
    for path in &marked {
        forget(&mut graph, path);
    }
    let extractors = registry();
    for path in changed.iter().filter(|path| !marked.contains(*path)) {
        patch_file(&mut graph, root, path, &extractors);
    }
    Some((graph, 0))
}

fn is_attributes_file(path: &str) -> bool {
    Path::new(path)
        .file_name()
        .is_some_and(|name| name == ".gitattributes")
}

/// Replace `path`'s entry with one extracted from the working tree, unless
/// its content is what the entry was extracted from. A path that is gone, or
/// is no longer a regular file (enumeration skips symlinks), leaves the graph.
fn patch_file(graph: &mut ResolvedGraph, root: &Path, path: &str, extractors: &[BoxedExtractor]) {
    let source = match read_source(root, Path::new(path)) {
        Ok(source) => source,
        Err(error) => {
            tracing::debug!(path, error = %format!("{error:#}"), "changed file left the graph");
            forget(graph, path);
            return;
        }
    };
    if graph
        .files
        .get(path)
        .is_some_and(|entry| entry.content_hash == source.hash)
    {
        return;
    }
    let entry = source.entry(extractors, Path::new(path));
    graph.files.insert(path.to_string(), entry);
    graph.overlaid.insert(path.to_string());
}

fn forget(graph: &mut ResolvedGraph, path: &str) {
    graph.files.remove(path);
    graph.overlaid.remove(path);
}
