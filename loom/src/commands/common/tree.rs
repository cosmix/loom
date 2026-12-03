//! Shared tree-rendering helpers used by multiple graph/status renderers (D-6).
//!
//! Canonical home for `compute_connector`, `format_dep_annotation`,
//! `sorted_by_level` and `count_per_level`, imported by `commands/graph/tree.rs`
//! and `commands/status/render/graph.rs`.

use std::collections::HashMap;

use colored::{Color, Colorize};

/// Order stages by level, then by id. A stage absent from `levels` is at level 0.
pub fn sorted_by_level<'a, T>(
    stages: &'a [T],
    levels: &HashMap<String, usize>,
    id_of: impl Fn(&T) -> &str,
) -> Vec<&'a T> {
    let mut sorted: Vec<&'a T> = stages.iter().collect();
    sorted.sort_by(|a, b| {
        let level_a = levels.get(id_of(a)).copied().unwrap_or(0);
        let level_b = levels.get(id_of(b)).copied().unwrap_or(0);
        level_a.cmp(&level_b).then_with(|| id_of(a).cmp(id_of(b)))
    });
    sorted
}

/// Count the stages at each level, which `compute_connector` needs to pick out
/// the last stage of a level.
pub fn count_per_level<T>(
    stages: &[&T],
    levels: &HashMap<String, usize>,
    id_of: impl Fn(&T) -> &str,
) -> HashMap<usize, usize> {
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for stage in stages {
        let level = levels.get(id_of(stage)).copied().unwrap_or(0);
        *counts.entry(level).or_insert(0) += 1;
    }
    counts
}

/// Compute the tree connector prefix for a stage at a given level.
///
/// Indents 3 columns per level and uses `└─ ` for the last stage at any level,
/// `├─ ` otherwise. Root-level stages get only the indent with no connector.
pub fn compute_connector(level: usize, index_in_level: usize, level_size: usize) -> String {
    let indent = "   ".repeat(level);

    if level == 0 {
        indent
    } else if index_in_level == level_size - 1 {
        format!("{indent}└─ ")
    } else {
        format!("{indent}├─ ")
    }
}

/// Format an inline dependency annotation: `  ← dep1, dep2` placed right after
/// the stage id. Colors each dep using the shared color map. Returns an empty
/// string when the stage has no deps.
pub fn format_dep_annotation(deps: &[String], color_map: &HashMap<&str, Color>) -> String {
    if deps.is_empty() {
        return String::new();
    }

    let colored_deps: Vec<String> = deps
        .iter()
        .map(|dep| {
            if let Some(&color) = color_map.get(dep.as_str()) {
                format!("{}", dep.color(color))
            } else {
                dep.clone()
            }
        })
        .collect();

    format!("  {} {}", "←".dimmed(), colored_deps.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_connector_root() {
        assert_eq!(compute_connector(0, 0, 3), "");
    }

    #[test]
    fn test_compute_connector_non_last() {
        assert_eq!(compute_connector(1, 0, 3), "   ├─ ");
    }

    #[test]
    fn test_compute_connector_last() {
        assert_eq!(compute_connector(1, 2, 3), "   └─ ");
    }

    #[test]
    fn test_compute_connector_deep_indent() {
        let result = compute_connector(2, 0, 2);
        assert!(result.starts_with("      ")); // 2*3 spaces
        assert!(result.contains("├─"));
    }

    #[test]
    fn test_format_dep_annotation_empty() {
        let map: HashMap<&str, Color> = HashMap::new();
        assert_eq!(format_dep_annotation(&[], &map), "");
    }

    #[test]
    fn test_format_dep_annotation_known_dep() {
        let mut map: HashMap<&str, Color> = HashMap::new();
        map.insert("dep-a", Color::Green);
        let deps = vec!["dep-a".to_string()];
        let result = format_dep_annotation(&deps, &map);
        assert!(result.contains("dep-a"));
        assert!(result.contains("←"));
    }

    #[test]
    fn test_format_dep_annotation_unknown_dep() {
        let map: HashMap<&str, Color> = HashMap::new();
        let deps = vec!["unknown".to_string()];
        let result = format_dep_annotation(&deps, &map);
        assert!(result.contains("unknown"));
    }
}
