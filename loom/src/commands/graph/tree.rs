//! Vertical tree display for stage dependency graphs
//!
//! Renders stages as a vertical tree with connectors and dependency annotations.
//!
//! The shared tree helpers (connectors, dependency annotations, level ordering)
//! live in `commands/common/tree.rs` (their canonical D-6 home) and are imported
//! by both this renderer and `commands/status/render/graph.rs`.

use std::collections::HashMap;

use colored::{Color, Colorize};

use crate::commands::common::tree::{
    compute_connector, count_per_level, format_dep_annotation, sorted_by_level,
};
use crate::models::stage::{Stage, StageStatus};

use super::colors::color_by_index;
use super::indicators::status_indicator;
use super::levels::compute_stage_levels;

/// Format base branch info for a stage
fn format_base_branch_info(stage: &Stage, color_map: &HashMap<&str, Color>) -> Option<String> {
    let base_branch = stage.base_branch.as_ref()?;

    let base_info = if stage.base_merged_from.is_empty() {
        // Single dependency - show which stage it inherited from
        if let Some(dep_id) = stage.dependencies.first() {
            let colored_dep = if let Some(&color) = color_map.get(dep_id.as_str()) {
                format!("{}", dep_id.color(color))
            } else {
                dep_id.clone()
            };
            format!(
                "  {} {} {}",
                "Base:".dimmed(),
                base_branch.cyan(),
                format!("(inherited from {colored_dep})").dimmed()
            )
        } else {
            format!("  {} {}", "Base:".dimmed(), base_branch.cyan())
        }
    } else {
        // Multiple dependencies - show merged sources
        let colored_sources: Vec<String> = stage
            .base_merged_from
            .iter()
            .map(|dep| {
                if let Some(&color) = color_map.get(dep.as_str()) {
                    format!("{}", dep.color(color))
                } else {
                    dep.clone()
                }
            })
            .collect();
        format!(
            "  {} {} {}",
            "Base:".dimmed(),
            base_branch.cyan(),
            format!("(merged from: {})", colored_sources.join(", ")).dimmed()
        )
    };

    Some(base_info)
}

/// Build a vertical tree display of stages
pub fn build_tree_display(stages: &[Stage]) -> String {
    if stages.is_empty() {
        return "(no stages found)".to_string();
    }

    let levels = compute_stage_levels(stages);

    let sorted_stages = sorted_by_level(stages, &levels, |s| s.id.as_str());

    // Create position-based color map so adjacent stages have different colors
    let color_map: HashMap<&str, Color> = sorted_stages
        .iter()
        .enumerate()
        .map(|(i, stage)| (stage.id.as_str(), color_by_index(i)))
        .collect();

    let level_counts = count_per_level(&sorted_stages, &levels, |s| s.id.as_str());
    let mut level_indices: HashMap<usize, usize> = HashMap::new();

    let mut output = String::new();

    for (global_index, stage) in sorted_stages.iter().enumerate() {
        let level = levels.get(&stage.id).copied().unwrap_or(0);
        let index_in_level = *level_indices.entry(level).or_insert(0);
        let level_size = level_counts.get(&level).copied().unwrap_or(1);

        let connector = compute_connector(level, index_in_level, level_size);
        let indicator = status_indicator(&stage.status);
        let deps = format_dep_annotation(&stage.dependencies, &color_map);
        let color = color_by_index(global_index);
        let colored_id = stage.id.color(color);
        output.push_str(&format!("{connector}{indicator}  {colored_id}{deps}\n"));

        // Increment index for this level
        *level_indices.get_mut(&level).unwrap() += 1;

        // Show base branch info for executing or queued stages with base branch set
        if matches!(stage.status, StageStatus::Executing | StageStatus::Queued) {
            if let Some(base_info) = format_base_branch_info(stage, &color_map) {
                output.push_str(&format!("{base_info}\n"));
            }
        }
    }

    output
}
