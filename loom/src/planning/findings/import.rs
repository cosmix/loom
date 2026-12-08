//! Importing a run review's open findings and questions.

use anyhow::{bail, Result};
use std::collections::HashSet;
use std::path::{Component, Path};

use super::edit::append_block;
use super::same::cited;
use super::write::{create_ledger_dir, update_ledger};
use super::{entry_text, next_id, parse, same_finding, title, Finding, Importance};
use crate::context::source_graph::body_hash;
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::fs::plan_review::SPEC_CONFORMANCE_PREFIX;
use crate::planning::kinds::{self, DocKind};
use crate::planning::paths::symlink_component;
use crate::planning::run_review::{reference_location, review_items, ReviewItem, ReviewSection};
use crate::planning::sections::github_slug;
use crate::planning::trace::settle::short_hash;

/// Import a review identified by the repository-relative path of its plan.
pub fn import_review(root: &Path, plan_rel: &Path, review_text: &str) -> Result<usize> {
    import_for_plan(root, plan_rel, None, review_text)
}

/// Import a generated review, taking its slug from the review path.
pub(crate) fn import_run_review(
    root: &Path,
    plan_rel: &Path,
    review_rel: &Path,
    review_text: &str,
) -> Result<usize> {
    import_for_plan(root, plan_rel, Some(review_rel), review_text)
}

fn import_for_plan(
    root: &Path,
    plan_rel: &Path,
    review_rel: Option<&Path>,
    review_text: &str,
) -> Result<usize> {
    let docs_root = docs_root_for(root)?;
    let DocKind::Plan {
        slug,
        feature: Some(feature),
        ..
    } = kinds::classify(plan_rel, &docs_root)
    else {
        return Ok(0);
    };
    let default_review = docs_root.plans().join(format!("REVIEW-PLAN-{slug}.md"));
    let DocKind::RunReview { slug } =
        kinds::classify(review_rel.unwrap_or(&default_review), &docs_root)
    else {
        bail!("invalid run review path for plan {}", plan_rel.display());
    };
    let candidates = candidates(root, &slug, review_text);
    import_candidates(root, &docs_root, &feature, candidates)
}

/// Lock the ledger, dedupe against a fresh read, and publish at most one replacement.
pub(super) fn import_candidates(
    root: &Path,
    docs_root: &DocsRoot,
    feature: &str,
    candidates: Vec<Finding>,
) -> Result<usize> {
    if candidates.is_empty() {
        return Ok(0);
    }
    create_ledger_dir(root, docs_root, feature)?;
    update_ledger(root, docs_root, feature, |existing| {
        let (text, added) = append(existing.unwrap_or_default(), candidates);
        Ok(((added > 0).then_some(text), added))
    })
}

fn append(existing: &str, candidates: Vec<Finding>) -> (String, usize) {
    // Collect sources even from entries the parser skipped.
    let mut known: HashSet<_> = existing
        .lines()
        .filter_map(|line| line.strip_prefix("Source:"))
        .map(|value| value.trim().to_owned())
        .collect();
    let mut ledger = parse(existing);
    let mut text = existing.to_owned();
    let mut added = 0;
    for mut candidate in candidates {
        if candidate
            .source
            .as_ref()
            .is_some_and(|source| !known.insert(source.clone()))
            || ledger
                .findings
                .iter()
                .any(|entry| same_finding(entry, &candidate))
        {
            continue;
        }
        candidate.id = next_id(&ledger);
        append_block(&mut text, &entry_text(&candidate));
        ledger.findings.push(candidate);
        added += 1;
    }
    (text, added)
}

/// Use the canonical plan name so a review imported from an archive has the same source.
fn source_line(slug: &str, anchor: &str, item: &ReviewItem) -> String {
    let hash = short_hash(&body_hash(item.text.as_bytes()));
    format!("REVIEW-PLAN-{slug}.md#{anchor} ({}, {hash})", item.stage_id)
}

/// Findings first, then questions, preserving each section's order.
pub(super) fn candidates(root: &Path, slug: &str, review_text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for section in [ReviewSection::OpenFindings, ReviewSection::OpenQuestions] {
        let anchor = github_slug(section.heading().trim_start_matches('#').trim());
        for item in review_items(review_text, section) {
            if item.text.is_empty() {
                continue;
            }
            let importance = if section == ReviewSection::OpenQuestions
                || item.text.starts_with(SPEC_CONFORMANCE_PREFIX)
            {
                Importance::High
            } else {
                Importance::Normal
            };
            found.push(Finding {
                where_: Some(where_of(root, slug, &item)),
                source: Some(source_line(slug, &anchor, &item)),
                title: title(&item.text),
                text: item.text,
                importance,
                ..Finding::default()
            });
        }
    }
    found
}

fn where_of(root: &Path, slug: &str, item: &ReviewItem) -> String {
    item.evidence
        .first()
        .map(String::as_str)
        .filter(|reference| is_file_reference(root, reference))
        .or_else(|| cited(&item.text).filter(|reference| is_file_reference(root, reference)))
        .map_or_else(|| format!("{slug} › {}", item.stage_id), str::to_owned)
}

fn is_file_reference(root: &Path, reference: &str) -> bool {
    let Some((path, _)) = reference_location(reference) else {
        return false;
    };
    let rel = Path::new(path.trim_start_matches("./"));
    rel.components()
        .all(|part| matches!(part, Component::Normal(_)))
        && matches!(symlink_component(root, rel), Ok(None))
        && root.join(rel).is_file()
}
