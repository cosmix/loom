//! Advisory ownership checks for the optional worker table in a description.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::super::types::StageDefinition;
use crate::fs::lexical::normalize_lexically;

mod tier;
pub use tier::{check_worker_tiers, worker_tier_counts};

type ClaimedPath = (String, bool);

#[derive(Debug)]
struct WorkerRow {
    worker: String,
    tier: Option<String>,
    row: usize,
    paths: Vec<ClaimedPath>,
}

struct TableHeader {
    worker: usize,
    files: usize,
    tier: Option<usize>,
    columns: usize,
}

#[derive(Debug)]
struct WorkerClaim {
    worker: String,
    path: String,
    row: usize,
    /// The path climbs out of the repository, so no declared pattern contains it.
    escapes: bool,
}

pub(super) fn check_worker_table_ownership(stages: &[StageDefinition]) -> Vec<String> {
    let mut warnings = Vec::new();

    for stage in stages {
        let claims = stage
            .description
            .as_deref()
            .map(worker_claims)
            .unwrap_or_default();
        warnings.extend(duplicate_claim_warnings(&stage.id, &claims));
        warnings.extend(outside_files_warnings(&stage.id, &stage.files, &claims));
    }

    warnings
}

fn worker_claims(description: &str) -> Vec<WorkerClaim> {
    worker_rows(description)
        .into_iter()
        .flat_map(|row| {
            row.paths
                .into_iter()
                .map(move |(path, escapes)| WorkerClaim {
                    worker: row.worker.clone(),
                    path,
                    row: row.row,
                    escapes,
                })
        })
        .collect()
}

fn worker_rows(description: &str) -> Vec<WorkerRow> {
    let lines: Vec<_> = description.lines().collect();
    let mut in_code_block = false;
    for index in 0..lines.len() {
        if lines[index].trim_start().starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }
        let Some((header, body_start)) = worker_table_header(&lines, index) else {
            continue;
        };
        if let Some(rows) = table_rows(&lines[body_start..], &header) {
            return rows;
        }
    }
    Vec::new()
}

fn worker_table_header(lines: &[&str], index: usize) -> Option<(TableHeader, usize)> {
    let header = markdown_row(lines[index])?;
    let table = TableHeader {
        worker: named_column(&header, "Worker")?,
        files: named_column(&header, "Files owned")?,
        tier: named_column(&header, "Tier"),
        columns: header.len(),
    };
    let body_start = lines
        .get(index + 1)
        .and_then(|line| markdown_row(line))
        .filter(|row| is_divider_row(row, header.len()))
        .map_or(index + 1, |_| index + 2);
    Some((table, body_start))
}

fn named_column(cells: &[&str], name: &str) -> Option<usize> {
    let mut indices = cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.eq_ignore_ascii_case(name))
        .map(|(index, _)| index);
    let index = indices.next()?;
    indices.next().is_none().then_some(index)
}

fn markdown_row(line: &str) -> Option<Vec<&str>> {
    let line = line.trim();
    let content = line.strip_prefix('|')?.strip_suffix('|')?;
    Some(content.split('|').map(str::trim).collect())
}

fn is_divider_row(cells: &[&str], column_count: usize) -> bool {
    cells.len() == column_count
        && cells.iter().all(|cell| {
            let dashes = cell.trim_matches(':');
            dashes.len() >= 3 && dashes.chars().all(|character| character == '-')
        })
}

/// One malformed body row invalidates the whole table.
fn table_rows(lines: &[&str], header: &TableHeader) -> Option<Vec<WorkerRow>> {
    let mut rows = Vec::new();
    for (row_index, line) in lines.iter().enumerate() {
        if !line.trim_start().starts_with('|') {
            break;
        }
        let cells = markdown_row(line)?;
        if cells.len() != header.columns || is_divider_row(&cells, header.columns) {
            return None;
        }
        if cells[header.worker].is_empty() {
            continue;
        }
        rows.push(WorkerRow {
            worker: cells[header.worker].to_string(),
            tier: header.tier.map(|column| cells[column].to_string()),
            row: row_index,
            paths: cells[header.files]
                .split([',', ';'])
                .filter_map(claim_path)
                .collect(),
        });
    }
    Some(rows)
}

/// A claimed path, lexically normalized; `None` for an empty cell. A path climbing out of
/// the repository keeps its spelling and is flagged as escaping.
fn claim_path(cell: &str) -> Option<(String, bool)> {
    let path = cell_path(cell);
    match normalize_lexically(Path::new(path)) {
        Some(normal) => non_empty(normal).map(|normal| (normal, false)),
        None => Some((path.to_owned(), true)),
    }
}

/// A declared pattern, lexically normalized; `None` when empty or climbing out of the
/// repository, so such a pattern contains no claim.
fn normalize_path(cell: &str) -> Option<String> {
    normalize_lexically(Path::new(cell_path(cell))).and_then(non_empty)
}

fn non_empty(path: PathBuf) -> Option<String> {
    let path = path.to_string_lossy().into_owned();
    (!path.is_empty()).then_some(path)
}

/// A cell's path without its trailing annotation and backticks.
fn cell_path(cell: &str) -> &str {
    strip_trailing_annotation(cell.trim())
        .trim()
        .trim_matches('`')
        .trim()
}

/// Strip a trailing parenthesised annotation like `` `path.rs` (new) `` or
/// `` `path.rs` (NEW) `` — a worker table cell may append one after the
/// path itself — before backticks are trimmed. Without this, the
/// annotation's parentheses and text end up folded into the "path".
fn strip_trailing_annotation(path: &str) -> &str {
    let trimmed = path.trim_end();
    if trimmed.ends_with(')') {
        if let Some(open) = trimmed.rfind('(') {
            return trimmed[..open].trim_end();
        }
    }
    trimmed
}

fn duplicate_claim_warnings(stage_id: &str, claims: &[WorkerClaim]) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut workers_by_path: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();

    for claim in claims {
        let workers = workers_by_path.entry(&claim.path).or_default();
        for (prior_worker, _prior_row) in workers.iter().copied().filter(|(prior_worker, row)| {
            *row != claim.row && *prior_worker != claim.worker.as_str()
        }) {
            warnings.push(format!(
                "Stage '{}': worker '{}' and worker '{}' both claim write ownership of '{}'",
                stage_id, prior_worker, claim.worker, claim.path
            ));
        }
        if !workers.iter().any(|(_, row)| *row == claim.row) {
            workers.push((&claim.worker, claim.row));
        }
    }

    warnings
}

fn outside_files_warnings(
    stage_id: &str,
    declared_files: &[String],
    claims: &[WorkerClaim],
) -> Vec<String> {
    claims
        .iter()
        .filter(|claim| claim.escapes || !matches_declared_files(&claim.path, declared_files))
        .map(|claim| {
            format!(
                "Stage '{}': worker '{}' claims write ownership of '{}', which is outside the stage's declared files patterns",
                stage_id, claim.worker, claim.path
            )
        })
        .collect()
}

fn matches_declared_files(path: &str, declared_files: &[String]) -> bool {
    declared_files
        .iter()
        .filter_map(|pattern| normalize_path(pattern))
        .any(|pattern| {
            path == pattern
                || glob::Pattern::new(&pattern).is_ok_and(|pattern| pattern.matches(path))
        })
}
