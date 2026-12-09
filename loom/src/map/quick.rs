//! Read-only answers for `loom map --outline` and `--find-all`, and for
//! callers that need exact-name definitions (`definitions`).
//!
//! Both need only per-file nodes, so neither resolves edges nor takes a
//! snapshot: the graph is the persisted slim index of the checkout's view
//! (`context::view::slim`) when it is current, else the persisted layers read
//! directly. Files changed since that graph was built are re-extracted in
//! memory, at most [`PATCH_CAP`] of them. Nothing here writes under `.loom`,
//! calls `ensure_snapshot`, or prints: pinned git builds its private
//! directories in the system's temporary directory, and a checkout with
//! nothing persisted gets `None`, so the caller decides what to do instead.

mod patch;

use std::path::{Path, PathBuf};

use crate::context::extract::registry;
use crate::context::graph_store::{GraphRead, GraphStore, ResolvedGraph};
use crate::context::hook_target::HookTarget;
use crate::context::local_overlay::OverlayScope;
use crate::context::refresh::snapshot::entries_are_current;
use crate::context::refresh::working_tree_with;
use crate::context::source_graph::SourceNode;
use crate::context::store::ContextStore;
use crate::fs::work_dir::WorkDir;
use crate::git::worktree::WorktreeGit;
use crate::map::views::{
    find_symbol_matches, headed_views, render_coverage, render_find_all, render_outline, MatchMode,
    ViewOptions,
};

use patch::{changed_paths, patch, Checkout};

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

/// Exact-name definitions from the persisted graph for the checkout holding
/// `dir`, patched with files that changed since it was built. `None` when no
/// persisted graph is readable or more files changed than were patched. Never
/// builds or writes a graph layer.
pub(crate) fn definitions(dir: &Path, name: &str, limit: usize) -> Option<Vec<Definition>> {
    definitions_of(&load(dir)?, name, limit)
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

/// The `--outline` and `--find-all` text for the checkout holding `dir`,
/// rendered as the full path renders those views: headings when both are
/// asked for, the coverage line, and the cap note last. `None` when no
/// persisted graph is readable.
pub(crate) fn answer(
    dir: &Path,
    outline: Option<&str>,
    find_all: Option<&str>,
    options: &ViewOptions,
) -> Option<String> {
    Some(render(&load(dir)?, outline, find_all, options))
}

fn render(
    quick: &QuickGraph,
    outline: Option<&str>,
    find_all: Option<&str>,
    options: &ViewOptions,
) -> String {
    let mut views = Vec::new();
    if let Some(arg) = outline {
        views.push(("outline", render_outline(&quick.graph, &quick.root, arg)));
    }
    if let Some(arg) = find_all {
        views.push(("find-all", render_find_all(&quick.graph, arg, options)));
    }
    let mut lines = headed_views(views);
    // The full footer's resolution line is left out: its counts come from
    // resolving edges, which this path never does.
    lines.push(render_coverage(&quick.graph));
    lines.extend(quick.note());
    lines.join("\n")
}

/// A persisted graph patched in memory.
pub(crate) struct QuickGraph {
    pub graph: ResolvedGraph,
    /// The checkout root the graph's paths are relative to.
    pub root: PathBuf,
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

/// The graph for the checkout holding `dir`, in the scope of the session
/// running this process: a stage session's overlay, any other checkout's local
/// overlay over the base for its HEAD.
pub(crate) fn load(dir: &Path) -> Option<QuickGraph> {
    let scope = HookTarget::from_environment().map_or(OverlayScope::Local, |target| target.overlay);
    load_scoped(dir, &scope)
}

/// [`load`] in an explicit scope.
pub(crate) fn load_scoped(dir: &Path, scope: &OverlayScope) -> Option<QuickGraph> {
    let work_dir = WorkDir::new(dir).ok()?;
    // `dir` may be a subdirectory (a hook's cwd); git, the scope and every
    // graph path are relative to the checkout root.
    let root = work_dir.project_root()?.to_path_buf();
    let store = ContextStore::open(&work_dir).ok()?;
    let graph_store = GraphStore::new(store.root(), work_dir.root());
    let git = WorktreeGit::pinned_checkout(&root)
        .ok()?
        .with_scratch_in_system_temp();
    let tree = working_tree_with(&git, &root).ok()?;
    let (plan, stage) = scope.resolve(&root);
    let read = graph_store
        .graph_read(&tree.head, Some((&plan, &stage)))
        .ok()?;
    let graph = persisted_graph(&graph_store, &read)?;
    let checkout = Checkout {
        root: &root,
        git: &git,
        head: &tree.head,
        generation: &tree.generation,
        dirty: &tree.dirty,
    };
    let changed = changed_paths(&checkout, &read)?;
    let (graph, unpatched) = patch(&root, graph, changed)?;
    Some(QuickGraph {
        graph,
        root,
        unpatched,
    })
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

#[cfg(test)]
mod tests;
