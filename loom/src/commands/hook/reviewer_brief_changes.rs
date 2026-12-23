//! The `## Changed files` section of a standard stage's reviewer brief: the
//! files the stage worktree changed against its merge base with the target
//! branch, each followed by the outline rows `loom map --outline` prints for it.
//! The reviewer has no shell, so this is how it learns where to Read first.

use std::path::Path;

use super::{clean, MARKER_PREFIX};
use crate::context::graph_store::{GraphStore, ResolvedGraph};
use crate::context::refresh::working_tree;
use crate::context::retrieve::StageQuery;
use crate::context::source_graph::read::source_identity;
use crate::context::store::ContextStore;
use crate::fs::work_dir::WorkDir;
use crate::git::branch::branch_ref;
use crate::git::changes::changes_since;
use crate::git::worktree::WorktreeGit;
use crate::map::views::symbol_rows;
use crate::models::stage::Stage;
use crate::verify::review::fingerprint::work_base;

/// Files listed; the rest are counted. Revisit if reviewers report stages that
/// change more files than this and miss the unlisted ones.
const MAX_FILES: usize = 40;
const MAX_ROWS_PER_FILE: usize = 12;
const MAX_PATH_BYTES: usize = 300;
const HEADING: &str = "## Changed files\n";
/// Room kept for the `... N more files` line.
const MORE_RESERVE: usize = 48;

/// One changed file and the outline rows the source graph holds for it.
pub(super) struct ChangedFile {
    /// Repository-relative, on one line.
    pub path: String,
    /// Rows in the `loom map --outline` layout, without its two-space indent.
    pub rows: Vec<String>,
}

pub(super) struct ChangedFiles {
    /// At most [`MAX_FILES`], sorted by path.
    pub files: Vec<ChangedFile>,
    /// Every changed file, listed or not.
    pub total: usize,
}

/// What the stage worktree changed against its [`work_base`] on `target`,
/// committed or not, or `None` when git cannot say or nothing changed. Outline
/// rows are left out when the stage's source graph cannot be read, and for a
/// file whose graph entry is not of its current content.
pub(super) fn collect(
    work_dir: &Path,
    stage: &Stage,
    worktree: &Path,
    target: &str,
) -> Option<ChangedFiles> {
    let git = WorktreeGit::discovered(worktree);
    let base = work_base(&git, &branch_ref(target)).ok()?;
    let paths: Vec<String> = changes_since(&git, &base, None).ok()?.into_iter().collect();
    if paths.is_empty() {
        return None;
    }
    let graph = stage_graph(work_dir, stage);
    let files = paths
        .iter()
        .take(MAX_FILES)
        .map(|path| ChangedFile {
            rows: graph
                .as_ref()
                .map_or_else(Vec::new, |graph| current_rows(graph, worktree, path)),
            path: clean(path, MAX_PATH_BYTES),
        })
        .collect();
    Some(ChangedFiles {
        files,
        total: paths.len(),
    })
}

/// The stage's retrieval graph as the worker brief reads it: the stage overlay
/// over the base of the current head. Never builds a layer, so a stage whose
/// graph was never refreshed gets no outlines.
fn stage_graph(work_dir: &Path, stage: &Stage) -> Option<ResolvedGraph> {
    let work = WorkDir::new(work_dir).ok()?;
    let project_root = work.project_root()?;
    let store = ContextStore::open(&work).ok()?;
    let (plan, stage_name) = StageQuery::stage_overlay_scope(stage).resolve(project_root);
    let graph_store = GraphStore::new(store.root(), work.root());
    let head = working_tree(project_root).ok()?.head;
    let read = graph_store
        .graph_read(&head, Some((&plan, &stage_name)))
        .ok()?;
    graph_store.retrieval_graph(&read).ok()
}

/// [`outline_rows`] when the graph's entry for `path` was extracted from the
/// file now in `worktree`, else none: the stage overlay is not refreshed on
/// every edit, and rows from an older version of the file would send the
/// reviewer to lines that hold something else.
fn current_rows(graph: &ResolvedGraph, worktree: &Path, path: &str) -> Vec<String> {
    let current = graph.files.get(path).is_some_and(|entry| {
        source_identity(worktree, Path::new(path))
            .is_ok_and(|identity| identity == entry.content_hash)
    });
    if current {
        outline_rows(graph, path)
    } else {
        Vec::new()
    }
}

/// At most [`MAX_ROWS_PER_FILE`] rows of `path`'s outline, in source order,
/// choosing top-level nodes before nested ones. Empty when the graph does not
/// hold the file.
fn outline_rows(graph: &ResolvedGraph, path: &str) -> Vec<String> {
    let Some(rows) = symbol_rows(graph, path) else {
        return Vec::new();
    };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&index| !rows[index].0);
    order.truncate(MAX_ROWS_PER_FILE);
    order.sort_unstable();
    order
        .into_iter()
        .map(|index| rows[index].1.trim_end().to_string())
        .collect()
}

/// The section, or an empty string when `budget` cannot hold even one path or
/// a line of it would read as a loom marker. A cap that bites drops outline
/// rows first (the last files lose theirs first), then trailing paths.
pub(super) fn render(changed: &ChangedFiles, budget: usize) -> String {
    let Some(mut spare) = budget.checked_sub(HEADING.len() + MORE_RESERVE) else {
        return String::new();
    };
    let mut shown = 0;
    let mut path_bytes = 0;
    for file in &changed.files {
        let cost = file.path.len() + 1;
        if path_bytes + cost > spare {
            break;
        }
        path_bytes += cost;
        shown += 1;
    }
    if shown == 0 {
        return String::new();
    }
    spare -= path_bytes;
    let mut out = String::from(HEADING);
    for file in &changed.files[..shown] {
        out.push_str(&file.path);
        out.push('\n');
        for row in &file.rows {
            let cost = row.len() + 3;
            if cost > spare {
                spare = 0;
                break;
            }
            spare -= cost;
            out.push_str("  ");
            out.push_str(row);
            out.push('\n');
        }
    }
    if changed.total > shown {
        out.push_str(&format!("... {} more files\n", changed.total - shown));
    }
    let forged = out
        .lines()
        .any(|line| line.trim_start().starts_with(MARKER_PREFIX));
    if forged {
        String::new()
    } else {
        out
    }
}

#[cfg(test)]
#[path = "reviewer_brief_changes_tests.rs"]
mod tests;
