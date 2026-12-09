//! The full read path of `loom map`: ensure the snapshot, then load its resolved view.

use std::path::Path;
use std::time::Instant;

use anyhow::{bail, Result};

use crate::context::freshness::GraphState;
use crate::context::graph_store::{GraphStore, ResolvedGraph};
use crate::context::refresh::{ensure_snapshot, SnapshotAction, SnapshotPolicy};
use crate::context::store::ContextStore;
use crate::context::view::ViewOrigin;
use crate::context::ResolutionStats;
use crate::fs::work_dir::WorkDir;
use crate::map::views::snapshot::{identity_of, SnapshotIdentity};
use crate::map::views::timings::{timed, Timings};

/// The resolved graph a request is answered from.
pub(super) struct Loaded {
    pub(super) graph: ResolvedGraph,
    pub(super) stats: ResolutionStats,
    pub(super) snapshot: SnapshotIdentity,
}

/// Ensure the local snapshot, then read the resolved view it selected.
///
/// The cache directory is not created up front: every cache write creates its own parent, and
/// a write the sandbox denies falls back to memory, so a read-only `.loom` still answers.
pub(super) fn load_graph(
    project_root: &Path,
    work_dir: &WorkDir,
    timings: &mut Timings,
) -> Result<Loaded> {
    let store = ContextStore::open(work_dir)?;
    let graph_store = GraphStore::new(store.root(), work_dir.root());
    let snapshot = timed(&mut timings.snapshot, || {
        ensure_snapshot(
            &store,
            &graph_store,
            project_root,
            SnapshotPolicy::LocalCurrent,
        )
    });
    // With no graph and no older base to serve there is nothing to answer
    // from: every view would print an empty result an agent reads as "no
    // symbols", so the command fails like `--window` does when it cannot answer.
    let state = snapshot.state();
    if matches!(state, GraphState::Unavailable | GraphState::NeverBuilt) {
        bail!("source graph {}: {}", state.as_str(), snapshot.reason);
    }
    if snapshot.action != SnapshotAction::Reused {
        eprintln!("{}", snapshot.describe());
    }
    let view_started = Instant::now();
    let overlay = snapshot
        .overlay
        .as_ref()
        .map(|(plan, stage)| (plan.as_str(), stage.as_str()));
    let view = graph_store.view(&snapshot.revision, overlay)?;
    let identity = identity_of(&graph_store, &snapshot, &view);
    let view_elapsed = view_started.elapsed();
    timings.view += view_elapsed;
    match view.origin {
        ViewOrigin::Materialized => timings.load += view_elapsed,
        ViewOrigin::Built => timings.resolve += view_elapsed,
    }
    Ok(Loaded {
        graph: view.graph,
        stats: view.stats,
        snapshot: identity,
    })
}
