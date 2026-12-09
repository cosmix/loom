//! Read-only answers for `loom map --outline` and `--find-all`, and for
//! callers that need exact-name definitions (`definitions`).
//!
//! Both need only per-file nodes, so neither resolves edges nor takes a
//! snapshot: the graph is the persisted slim index of the checkout's view
//! (`context::view::slim`) when it is current, else the persisted layers read
//! directly. Files changed since that graph was built are re-extracted in
//! memory, at most [`PATCH_CAP`] of them. Nothing here writes under `.loom`,
//! calls `ensure_snapshot`, or prints: a checkout with nothing persisted gets
//! `None`, and the caller decides what to do instead.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use colored::Colorize;

use crate::commands::hook::target::HookTarget;
use crate::context::census::attributes;
use crate::context::extract::registry;
use crate::context::graph_store::{GraphRead, GraphStore, ResolvedGraph};
use crate::context::local_overlay::OverlayScope;
use crate::context::refresh::snapshot::entries_are_current;
use crate::context::refresh::{excluded, working_tree, BoxedExtractor};
use crate::context::source_graph::read::read_source;
use crate::context::source_graph::SourceNode;
use crate::context::store::ContextStore;
use crate::fs::work_dir::WorkDir;
use crate::git::worktree::WorktreeGit;
use crate::map::views::{
    find_symbol_matches, render_find_all, render_outline, MatchMode, ViewOptions,
};

/// Most files re-extracted in memory per call. Past it the persisted graph is
/// answered as it is, with a note: a tree that far from its graph is rebuilt
/// by the next snapshot, and extracting hundreds of files per query would cost
/// more than the rebuild this path exists to avoid.
const PATCH_CAP: usize = 200;

/// One exact-name definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Definition {
    /// Repository-relative path.
    pub path: String,
    /// 1-based first line of the node.
    pub line: u32,
    /// Node kind as `loom map --find-all` prints it.
    pub kind: String,
    pub signature: Option<String>,
}

/// Exact-name definitions from the persisted graph for the checkout at `project_root`,
/// patched with files that changed since it was built. `None` when no persisted graph is
/// readable or more files changed than were patched. Never builds or writes a graph layer.
pub(crate) fn definitions(
    project_root: &Path,
    name: &str,
    limit: usize,
) -> Option<Vec<Definition>> {
    definitions_of(&load(project_root)?, name, limit)
}

/// [`definitions`] over a loaded graph. `None` when changed files were left
/// unpatched: an exact-name answer that may miss them would read as complete.
fn definitions_of(quick: &QuickGraph, name: &str, limit: usize) -> Option<Vec<Definition>> {
    (quick.unpatched == 0).then(|| definitions_in(quick, name, limit))
}

/// The exact-name definitions of `name` in `quick`, in path and line order.
fn definitions_in(quick: &QuickGraph, name: &str, limit: usize) -> Vec<Definition> {
    let (mut nodes, mode) = find_symbol_matches(&quick.graph, name);
    if mode != MatchMode::Exact {
        return Vec::new();
    }
    nodes.sort_by(|a, b| (&a.path, a.span.line_start).cmp(&(&b.path, b.span.line_start)));
    nodes.into_iter().take(limit).map(definition).collect()
}

fn definition(node: &SourceNode) -> Definition {
    Definition {
        path: node.path.to_string_lossy().into_owned(),
        line: u32::try_from(node.span.line_start).unwrap_or(u32::MAX),
        kind: node.kind.as_str().to_string(),
        signature: (!node.signature.is_empty()).then(|| node.signature.clone()),
    }
}

/// The `--outline` and `--find-all` text for the checkout at `project_root`,
/// rendered exactly as the full path renders those views, with headings when
/// both are asked for and the cap note last. `None` when no persisted graph is
/// readable.
pub(crate) fn answer(
    project_root: &Path,
    outline: Option<&str>,
    find_all: Option<&str>,
    options: &ViewOptions,
) -> Option<String> {
    Some(render(
        &load(project_root)?,
        project_root,
        outline,
        find_all,
        options,
    ))
}

fn render(
    quick: &QuickGraph,
    project_root: &Path,
    outline: Option<&str>,
    find_all: Option<&str>,
    options: &ViewOptions,
) -> String {
    let mut views = Vec::new();
    if let Some(arg) = outline {
        views.push(("outline", render_outline(&quick.graph, project_root, arg)));
    }
    if let Some(arg) = find_all {
        views.push(("find-all", render_find_all(&quick.graph, arg, options)));
    }
    let headings = views.len() > 1;
    let mut lines = Vec::new();
    for (name, rendered) in views {
        if headings {
            lines.push(format!("== {name} ==").bold().to_string());
        }
        lines.push(rendered);
    }
    lines.extend(quick.note());
    lines.join("\n")
}

/// A persisted graph patched in memory.
pub(crate) struct QuickGraph {
    pub graph: ResolvedGraph,
    /// Files changed since the graph was built that were left unpatched
    /// because there were more than [`PATCH_CAP`].
    pub unpatched: usize,
}

impl QuickGraph {
    /// The one line saying the answer may miss changed files.
    pub(crate) fn note(&self) -> Option<String> {
        (self.unpatched > 0).then(|| {
            format!(
                "note: {} files changed since the graph was built; results may miss them",
                self.unpatched
            )
        })
    }
}

/// The graph for the checkout at `project_root`, in the scope of the session
/// running this process: a stage session's overlay, any other checkout's local
/// overlay over the base for its HEAD.
pub(crate) fn load(project_root: &Path) -> Option<QuickGraph> {
    let scope = HookTarget::from_environment().map_or(OverlayScope::Local, |target| target.overlay);
    load_scoped(project_root, &scope)
}

/// [`load`] in an explicit scope.
pub(crate) fn load_scoped(project_root: &Path, scope: &OverlayScope) -> Option<QuickGraph> {
    let work_dir = WorkDir::new(project_root).ok()?;
    let store = ContextStore::open(&work_dir).ok()?;
    let graph_store = GraphStore::new(store.root(), work_dir.root());
    let tree = working_tree(project_root).ok()?;
    let (plan, stage) = scope.resolve(project_root);
    let read = graph_store
        .graph_read(&tree.head, Some((&plan, &stage)))
        .ok()?;
    let graph = persisted_graph(&graph_store, &read)?;
    let checkout = Checkout {
        root: project_root,
        head: &tree.head,
        generation: &tree.generation,
        dirty: &tree.dirty,
    };
    let changed = changed_paths(&checkout, &read)?;
    patch(project_root, graph, changed)
}

/// The persisted graph of `read`: its slim index when current, else its
/// layers. `None` when neither a base layer for its revision nor a complete
/// overlay exists, or the layers were written by another schema or another
/// extractor than the ones registered now (the full path rebuilds those).
fn persisted_graph(graph_store: &GraphStore, read: &GraphRead<'_>) -> Option<ResolvedGraph> {
    if let Some(graph) = graph_store.persisted_slim_graph(read) {
        return Some(graph);
    }
    if !(read.has_complete_overlay() || graph_store.has_base_layer(&read.revision)) {
        return None;
    }
    let (graph, schema_current) = graph_store.resolve_read(read).ok()?;
    (schema_current && entries_are_current(&graph.files, &registry())).then_some(graph)
}

/// The working tree a read is checked against.
struct Checkout<'a> {
    root: &'a Path,
    head: &'a str,
    generation: &'a str,
    /// Paths `git status` reports changed against HEAD.
    dirty: &'a BTreeMap<String, String>,
}

/// Paths whose persisted entry may not describe the working tree: those dirty
/// now, those committed since the read's revision, and those an overlay took
/// from the working tree rather than the index when it was built (no blob id
/// recorded), which a later revert leaves stale. Empty when the graph was
/// built from exactly this tree. `None` when git cannot list the commits.
fn changed_paths(checkout: &Checkout<'_>, read: &GraphRead<'_>) -> Option<BTreeSet<String>> {
    let built_here = match &read.overlay {
        Some(layer) => layer.revision == checkout.head && layer.generation == checkout.generation,
        None => read.revision == checkout.head && checkout.dirty.is_empty(),
    };
    if built_here {
        return Some(BTreeSet::new());
    }
    let mut paths: BTreeSet<String> = checkout.dirty.keys().cloned().collect();
    if read.revision != checkout.head {
        paths.extend(committed_since(checkout.root, &read.revision)?);
    }
    if let Some(layer) = &read.overlay {
        paths.extend(layer.worktree_built_paths().cloned());
    }
    paths.retain(|path| !excluded(path));
    Some(paths)
}

/// Paths changed between `revision` and HEAD, both sides of a rename included.
fn committed_since(root: &Path, revision: &str) -> Option<Vec<String>> {
    if revision.is_empty() {
        return None;
    }
    let git = WorktreeGit::pinned_checkout(root).ok()?;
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

/// Re-extract each of `changed` into `graph`, or leave the graph as it is and
/// count them when there are more than [`PATCH_CAP`]. `None` when git cannot
/// tell which of them are generated or vendored.
fn patch(root: &Path, mut graph: ResolvedGraph, changed: BTreeSet<String>) -> Option<QuickGraph> {
    let unpatched = changed.len();
    if unpatched == 0 || unpatched > PATCH_CAP {
        return Some(QuickGraph { graph, unpatched });
    }
    let candidates: Vec<&str> = changed.iter().map(String::as_str).collect();
    // Enumeration leaves generated and vendored paths out of every layer.
    let attributes = attributes(root, &candidates).ok()?;
    let extractors = registry();
    for path in &changed {
        if attributes.is_vendored_or_generated(path) {
            forget(&mut graph, path);
        } else {
            patch_file(&mut graph, root, path, &extractors);
        }
    }
    Some(QuickGraph {
        graph,
        unpatched: 0,
    })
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

#[cfg(test)]
mod tests;
