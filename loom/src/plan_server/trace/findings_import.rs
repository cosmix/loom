//! Importing the findings of past runs into each feature's ledger (common.md D5): one pass at
//! server start, then again for the features a watcher batch touches. The trace GET never writes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use anyhow::Result;

use crate::fs::locking::plan_lock_dir;
use crate::plan_server::context::PlanContext;
use crate::plan_server::review::built::run_review_paths;
use crate::planning::findings::pending::import_pending;
use crate::planning::kinds::{self, DocKind};
use crate::planning::project::Project;
use crate::planning::watch::Batch;

const WORKER: &str = "loom-plan-findings-import";

/// Start the first pass and register the batch hook. A read-only server does neither.
pub(super) fn install(ctx: &Arc<PlanContext>) {
    if ctx.read_only().is_read_only() {
        return;
    }
    // A session's sandbox cannot create the lock directory its ledger commands need.
    if let Err(error) = plan_lock_dir() {
        tracing::warn!("cannot create the plan lock directory: {error:#}");
    }
    ctx.on_batch(Box::new(|ctx, batch| {
        let features = touched(&ctx.project(), batch);
        import_all(ctx, features);
    }));
    let worker = Arc::clone(ctx);
    let spawned = thread::Builder::new()
        .name(WORKER.to_owned())
        .spawn(move || {
            let features = worker.project().tree.feature_names();
            import_all(&worker, features);
        });
    match spawned {
        Ok(handle) => ctx.own_worker(WORKER, handle, None),
        Err(error) => tracing::warn!("cannot start the findings import: {error}"),
    }
}

/// Import the run reviews of `feature`'s plans that its ledger lacks. Returns how many entries
/// were added; a read-only server adds none.
pub fn import_feature(ctx: &PlanContext, feature: &str) -> Result<usize> {
    if ctx.read_only().is_read_only() {
        return Ok(0);
    }
    let paths: Vec<PathBuf> = {
        let project = ctx.project();
        let plans = project.tree.plans.values();
        plans
            .filter(|plan| plan.feature.as_deref() == Some(feature))
            .flat_map(|plan| run_review_paths(&project, &plan.slug))
            .collect()
    };
    if paths.is_empty() {
        return Ok(0);
    }
    import_pending(ctx.root(), feature, &paths)
}

/// Import each feature in turn, stopping once the server is stopping.
fn import_all(ctx: &PlanContext, features: BTreeSet<String>) {
    for feature in features {
        if ctx.is_stopping() {
            return;
        }
        if let Err(error) = import_feature(ctx, &feature) {
            tracing::warn!("cannot import the findings of {feature}: {error:#}");
        }
    }
}

/// The features whose plans directory, or a run review at the top of `plans/`, is in `batch`.
fn touched(project: &Project, batch: &Batch) -> BTreeSet<String> {
    let paths = batch.added.iter().chain(&batch.changed);
    let paths = paths.chain(batch.renamed.iter().map(|(_, to)| to));
    paths.filter_map(|path| feature_of(project, path)).collect()
}

fn feature_of(project: &Project, path: &Path) -> Option<String> {
    let docs_root = &project.tree.docs_root;
    let plans = kinds::plans_dir(None, docs_root);
    let below = path.strip_prefix(&plans).ok()?;
    let first = below.components().next()?.as_os_str().to_str()?;
    if below.components().count() > 1 && kinds::is_feature_name(first) {
        return Some(first.to_owned());
    }
    let DocKind::RunReview { slug } = kinds::classify(path, docs_root) else {
        return None;
    };
    project.tree.plan(&slug)?.feature.clone()
}

#[cfg(test)]
#[path = "findings_import_tests.rs"]
mod tests;
