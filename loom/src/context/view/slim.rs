//! The slim index: the part of a resolved view that prompt-time retrieval reads.
//!
//! A resolved view carries every edge, every import binding and the dependency
//! index, which `loom map` needs and retrieval never touches. The prompt hook
//! pays for parsing all of it on every prompt, so a persisted view gets a
//! sibling file (`<view>.slim.json`) holding a [`ResolvedGraph`] reduced to
//! what retrieval consumes: every file entry with its nodes, coverage and
//! content hash intact (the lexical index key and window checks read them), and
//! only the edges that source expansion can walk, each cut to the fields it
//! reads.
//!
//! The file names the [`ViewIdentity`] it was derived from and is served only
//! when that equals the identity requested and the full view file is current.
//! It is written after the view, each by an atomic replacement, so a reader
//! sees an old pair, a new view with an old slim index (identity mismatch), or
//! a new pair, and falls back to the full view in the middle case.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::{ResolvedView, ViewIdentity, ViewOrigin};
use crate::context::graph_store::{FileEntry, GraphRead, GraphStore, ResolvedGraph};
use crate::context::rank_source::expansion_edge;
use crate::context::source_graph::SourceEdge;
use crate::context::store::compact_json;

/// Extension chain of a slim index file, after the view's own stem.
const SLIM_EXTENSION: &str = "slim.json";

/// The persisted slim index.
#[derive(Serialize, Deserialize)]
struct SlimView {
    identity: ViewIdentity,
    graph: ResolvedGraph,
}

/// Where the slim index of the view persisted at `view_path` lives.
pub(super) fn slim_path(view_path: &Path) -> PathBuf {
    view_path.with_extension(SLIM_EXTENSION)
}

/// Whether `path` is a slim index rather than a view.
pub(crate) fn is_slim_file(path: &Path) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.ends_with(".slim.json"))
}

/// `graph` reduced to what retrieval reads: see the module docs.
pub(super) fn slim_graph(graph: &ResolvedGraph) -> ResolvedGraph {
    let files = graph
        .files
        .iter()
        .map(|(path, entry)| {
            let slim = FileEntry {
                content_hash: entry.content_hash.clone(),
                nodes: entry.nodes.clone(),
                edges: entry
                    .edges
                    .iter()
                    .filter(|edge| expansion_edge(edge))
                    .map(slim_edge)
                    .collect(),
                coverage: entry.coverage.clone(),
                imports: Vec::new(),
            };
            (path.clone(), slim)
        })
        .collect();
    ResolvedGraph {
        base_revision: graph.base_revision.clone(),
        overlaid: graph.overlaid.clone(),
        files,
    }
}

/// An expandable edge with the fields source expansion reads: its endpoints,
/// kind, provenance, confidence and first reference site.
fn slim_edge(edge: &SourceEdge) -> SourceEdge {
    SourceEdge {
        from: edge.from.clone(),
        to: edge.to.clone(),
        kind: edge.kind,
        provenance: edge.provenance,
        confidence: edge.confidence,
        symbol: String::new(),
        sites: edge.sites.first().cloned().into_iter().collect(),
        candidates: Vec::new(),
        receiver: None,
    }
}

impl GraphStore {
    /// The graph prompt-time retrieval ranks over: the slim index when it is
    /// current, else the full view's graph (and the slim index is rewritten
    /// from it when the view came off disk).
    pub(crate) fn retrieval_graph(&self, read: &GraphRead<'_>) -> Result<ResolvedGraph> {
        if let Some(graph) = self.persisted_slim_graph(read) {
            return Ok(graph);
        }
        let view = self.view_read(read)?;
        self.restore_slim(&view, read);
        Ok(view.graph)
    }

    /// The persisted slim graph of `read`, only while its view file is current
    /// on disk and this process holds no newer in-memory view. Never builds
    /// or writes anything, so a read-only caller (`map::quick`) can use it.
    pub(crate) fn persisted_slim_graph(&self, read: &GraphRead<'_>) -> Option<ResolvedGraph> {
        if !(read.has_complete_overlay() || self.has_base_layer(&read.revision)) {
            return None;
        }
        let (identity, overlay) = self.view_identity(read);
        let view_path = self.view_path(&identity, overlay);
        if self.holds_view(&identity, &view_path) || !self.view_file_current(&identity, overlay) {
            return None;
        }
        let slim = read_slim(&slim_path(&view_path))?;
        (slim.identity == identity).then_some(slim.graph)
    }

    /// Rewrite the slim index after a fall back to a view parsed from disk.
    /// A view built in this process wrote its own when it was persisted.
    fn restore_slim(&self, view: &ResolvedView, read: &GraphRead<'_>) {
        if view.origin != ViewOrigin::Materialized {
            return;
        }
        let (identity, overlay) = self.view_identity(read);
        let view_path = self.view_path(&identity, overlay);
        if view.identity == identity && self.view_file_current(&identity, overlay) {
            self.write_slim(view, &view_path);
        }
    }

    /// Persist the slim index of `view` beside the view file at `view_path`.
    /// Best-effort: a missing or mismatched slim index only costs a read of
    /// the full view.
    pub(super) fn write_slim(&self, view: &ResolvedView, view_path: &Path) {
        if let Err(error) = write_slim_file(view, &slim_path(view_path)) {
            tracing::debug!(path = %view_path.display(), %error, "failed to write the slim index");
        }
    }
}

/// Parse the slim index at `path`; a missing, unreadable or unparseable file is
/// a miss.
fn read_slim(path: &Path) -> Option<SlimView> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(path = %path.display(), %error, "cannot read a slim index");
            return None;
        }
    };
    match serde_json::from_slice(&bytes) {
        Ok(slim) => Some(slim),
        Err(error) => {
            tracing::warn!(path = %path.display(), %error, "discarding an unparseable slim index");
            None
        }
    }
}

fn write_slim_file(view: &ResolvedView, path: &Path) -> Result<()> {
    let slim = SlimView {
        identity: view.identity.clone(),
        graph: slim_graph(&view.graph),
    };
    let content = compact_json(&slim)?;
    crate::fs::locking::locked_write(path, &content)
        .with_context(|| format!("Failed to write slim index: {}", path.display()))
}
