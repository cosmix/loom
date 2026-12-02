//! Refresh `INDEX.md` and rebuild derived context artifacts.

use super::context::resolve;
use crate::context::refresh::{refresh, RefreshOutcome, SemanticLayer, SemanticOutcome};
use crate::fs::knowledge::KnowledgeDir;
use anyhow::{Context, Result};
use colored::Colorize;

/// Refresh `INDEX.md` after edits to the knowledge tree, then rebuild the
/// derived context artifacts. Index write failures warn and allow the catalog
/// rebuild to proceed.
pub fn sync(structural_only: bool, json: bool) -> Result<()> {
    let (knowledge_root, store) = resolve()?;
    KnowledgeDir::from_root(&knowledge_root).refresh_index();
    let outcome =
        refresh(&store, &knowledge_root, structural_only).with_context(catalog_failure_context)?;

    if json {
        print_json(&outcome)
    } else {
        print_human(&outcome);
        Ok(())
    }
}

fn catalog_failure_context() -> &'static str {
    "the knowledge index step completed before this failure; rebuilding the derived context \
     catalog failed (cached state under .loom/cache/ that a re-run rebuilds)"
}

fn print_json(outcome: &RefreshOutcome) -> Result<()> {
    let payload = serde_json::json!({
        "rebuilt": outcome.rebuilt,
        "revision": outcome.structural.revision,
        "files": outcome.report.as_ref().map(|report| report.files),
        "chunks": outcome.report.as_ref().map(|report| report.chunks),
        "issues": outcome.report.as_ref().map(|report| report.issues.len()),
        "semantic": semantic_json(&outcome.semantic),
    });
    println!("{}", serde_json::to_string_pretty(&payload)?);
    Ok(())
}

/// The source-graph half of the `--json` payload. `layer` is the
/// machine-readable discriminator; a caller must never have to substring-match
/// `detail` prose to learn which layer it got.
fn semantic_json(semantic: &SemanticOutcome) -> serde_json::Value {
    let (layer, revision, plan, stage, detail) = match &semantic.layer {
        SemanticLayer::Base { revision } => (
            "base",
            Some(revision.as_str()),
            None,
            None,
            semantic.freshness.detail.as_deref(),
        ),
        SemanticLayer::BaseAndLocalOverlay {
            revision,
            plan,
            stage,
        } => (
            "base-and-local-overlay",
            Some(revision.as_str()),
            Some(plan.as_str()),
            Some(stage.as_str()),
            semantic.freshness.detail.as_deref(),
        ),
        SemanticLayer::Skipped { reason } => ("skipped", None, None, None, Some(reason.as_str())),
    };
    serde_json::json!({
        "action": semantic.action().map(|action| action.as_str()).unwrap_or("skipped"),
        "layer": layer,
        "revision": revision,
        "plan": plan,
        "stage": stage,
        "files": semantic.counters.files_enumerated,
        "parsed": semantic.counters.files_parsed,
        "reused": semantic.counters.files_reused,
        "deleted": semantic.counters.files_deleted,
        "elapsed_ms": semantic.elapsed_ms(),
        "nodes": semantic.nodes,
        "edges": semantic.edges,
        "counters": &semantic.counters,
        "stale": semantic.freshness.stale,
        "detail": detail,
    })
}

pub(super) fn print_human(outcome: &RefreshOutcome) {
    if outcome.rebuilt {
        println!("{} Rebuilt the context catalog", "✓".green().bold());
    } else {
        println!("{} Catalog already current", "─".dimmed());
    }
    println!("  {} {}", "Revision:".cyan(), outcome.structural.revision);

    if let Some(report) = &outcome.report {
        println!("  {} {}", "Files:".cyan(), report.files);
        println!("  {} {}", "Chunks:".cyan(), report.chunks);
        println!("  {} {}", "Issues:".cyan(), report.issues.len());
    }
    print_semantic(&outcome.semantic);
}

/// One honest line about the source-graph (semantic) layer. `loom knowledge
/// sync` drives BOTH layers, and printing only the catalog is what made the
/// command look like it did nothing.
fn print_semantic(semantic: &SemanticOutcome) {
    println!("{}", semantic.describe());
}

#[cfg(test)]
#[path = "tests_sync.rs"]
mod tests;
