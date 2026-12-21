//! Plan shape: depth, level widths, edges and worker counts.

use std::collections::{HashMap, HashSet};

use crate::models::levels::compute_all_levels;

use super::super::detect::detect_stage_type;
use super::super::types::{StageDefinition, StageType};
use super::{glob_prefixes_overlap, transitive_dependencies};

/// Worker rows on a floor lane and above it (see w1: worker_tier_counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TierCounts {
    pub floor: usize,
    pub above: usize,
}

/// A dependency edge between two implementation stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeEdge {
    pub stage: String,
    pub depends_on: String,
    pub shared: Vec<String>,
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanShape {
    pub implementation_stages: usize,
    pub depth: usize,
    pub level_widths: Vec<usize>,
    pub run_parallel: usize,
    pub default_parallel: usize,
    pub edges: Vec<ShapeEdge>,
    pub workers: TierCounts,
}

type Ancestors = (String, Vec<String>);

fn item_id(item: &Ancestors) -> &str {
    &item.0
}

fn item_dependencies(item: &Ancestors) -> &[String] {
    &item.1
}

/// Compute level widths over standard stages only, preserving ordering through
/// non-standard stages via transitive dependency closures.
fn level_widths(
    stages: &[StageDefinition],
    standard: &[usize],
    index_by_id: &HashMap<&str, usize>,
) -> Vec<usize> {
    let items: Vec<Ancestors> = standard
        .iter()
        .map(|&index| {
            let closure = transitive_dependencies(index, stages, index_by_id);
            let ancestors = standard
                .iter()
                .filter(|&&other| closure.contains(&other))
                .map(|&other| stages[other].id.clone())
                .collect();
            (stages[index].id.clone(), ancestors)
        })
        .collect();
    let levels = compute_all_levels(&items, item_id, item_dependencies);
    let depth = levels.values().max().map_or(0, |top| top + 1);
    let mut widths = vec![0; depth];
    for level in levels.values() {
        widths[*level] += 1;
    }
    widths
}

/// Entries of two stages' `files:` lists that overlap under the rule of
/// `check_overlapping_files_without_dependency`, in the dependent stage's order.
/// An identical pair shows once as the pattern; a prefix overlap shows as
/// `"<own> ~ <other>"`.
fn shared_files(own: &[String], other: &[String]) -> Vec<String> {
    let mut shared: Vec<String> = Vec::new();
    for mine in own {
        for theirs in other {
            if !glob_prefixes_overlap(mine, theirs) {
                continue;
            }
            let entry = if mine == theirs {
                mine.clone()
            } else {
                format!("{mine} ~ {theirs}")
            };
            if !shared.contains(&entry) {
                shared.push(entry);
            }
        }
    }
    shared
}

/// The stage's `dependency_why` entry for `depends_on`, trimmed; None when absent or blank.
fn reason_for(stage: &StageDefinition, depends_on: &str) -> Option<String> {
    stage
        .dependency_why
        .get(depends_on)
        .map(|why| why.trim())
        .filter(|why| !why.is_empty())
        .map(str::to_string)
}

fn shape_edges(
    stages: &[StageDefinition],
    standard: &[usize],
    index_by_id: &HashMap<&str, usize>,
) -> Vec<ShapeEdge> {
    let standard_set: HashSet<usize> = standard.iter().copied().collect();
    let mut edges = Vec::new();
    for &stage_idx in standard {
        let stage = &stages[stage_idx];
        let mut seen = HashSet::new();
        for depends_on in &stage.dependencies {
            if !seen.insert(depends_on.as_str()) {
                continue;
            }
            let Some(&dep_idx) = index_by_id.get(depends_on.as_str()) else {
                continue;
            };
            if !standard_set.contains(&dep_idx) {
                continue;
            }
            edges.push(ShapeEdge {
                stage: stage.id.clone(),
                depends_on: depends_on.clone(),
                shared: shared_files(&stage.files, &stages[dep_idx].files),
                why: reason_for(stage, depends_on),
            });
        }
    }
    edges
}

/// Compute the shape of a plan's implementation (`StageType::Standard`) stages.
pub fn plan_shape(
    stages: &[StageDefinition],
    default_parallel: usize,
    workers: TierCounts,
) -> PlanShape {
    let index_by_id: HashMap<&str, usize> = stages
        .iter()
        .enumerate()
        .map(|(index, stage)| (stage.id.as_str(), index))
        .collect();
    let standard: Vec<usize> = stages
        .iter()
        .enumerate()
        .filter(|(_, stage)| matches!(detect_stage_type(stage), StageType::Standard))
        .map(|(index, _)| index)
        .collect();
    let level_widths = level_widths(stages, &standard, &index_by_id);
    let edges = shape_edges(stages, &standard, &index_by_id);
    let depth = level_widths.len();
    let run_parallel = level_widths.iter().copied().max().unwrap_or(0);

    PlanShape {
        implementation_stages: standard.len(),
        depth,
        level_widths,
        run_parallel,
        default_parallel,
        edges,
        workers,
    }
}
