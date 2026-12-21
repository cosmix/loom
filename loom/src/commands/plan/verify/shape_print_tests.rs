//! Formatting tests for the plan-shape block.

use super::shape_print::shape_lines;
use crate::plan::schema::{PlanShape, ShapeEdge, TierCounts};

fn edge(stage: &str, depends_on: &str, shared: &[&str], why: Option<&str>) -> ShapeEdge {
    ShapeEdge {
        stage: stage.to_string(),
        depends_on: depends_on.to_string(),
        shared: shared.iter().map(|entry| (*entry).to_string()).collect(),
        why: why.map(str::to_string),
    }
}

fn base_shape() -> PlanShape {
    PlanShape {
        implementation_stages: 0,
        depth: 0,
        level_widths: Vec::new(),
        run_parallel: 0,
        default_parallel: 4,
        edges: Vec::new(),
        workers: TierCounts::default(),
    }
}

#[test]
fn the_example_plan_prints_its_block() {
    let shape = PlanShape {
        implementation_stages: 4,
        depth: 3,
        level_widths: vec![1, 2, 1],
        run_parallel: 2,
        default_parallel: 4,
        edges: vec![
            edge("api", "skeleton", &["src/api/** ~ src/api/mod.rs"], None),
            edge("ui", "skeleton", &[], None),
            edge(
                "docs",
                "api",
                &[],
                Some("the docs build reads the registry the api fills"),
            ),
        ],
        workers: TierCounts { floor: 1, above: 1 },
    };

    assert_eq!(
        shape_lines(&shape),
        vec![
            "Implementation stages: 4",
            "Depth: 3",
            "Width by level: 1, 2, 1",
            "loom run -p 2 runs the widest level at once (default: 4)",
            "Edges between implementation stages:",
            "  api depends on skeleton: shares src/api/** ~ src/api/mod.rs",
            "  ui depends on skeleton: shares no files",
            "  docs depends on api: shares no files (why: the docs build reads the registry the api fills)",
            "Workers: 1 on a floor lane, 1 above it",
        ]
    );
}

#[test]
fn a_plan_without_implementation_stages_prints_the_count_only() {
    assert_eq!(shape_lines(&base_shape()), vec!["Implementation stages: 0"]);

    let with_workers = PlanShape {
        workers: TierCounts { floor: 2, above: 1 },
        ..base_shape()
    };
    assert_eq!(
        shape_lines(&with_workers),
        vec![
            "Implementation stages: 0",
            "Workers: 2 on a floor lane, 1 above it",
        ]
    );
}

#[test]
fn a_plan_without_edges_says_none() {
    let shape = PlanShape {
        implementation_stages: 2,
        depth: 1,
        level_widths: vec![2],
        run_parallel: 2,
        ..base_shape()
    };

    let lines = shape_lines(&shape);
    assert!(lines.contains(&"Edges between implementation stages: none".to_string()));
    assert!(!lines.iter().any(|line| line.starts_with("  ")));
}

#[test]
fn a_long_shared_list_is_cut_after_five_entries() {
    let shape = PlanShape {
        implementation_stages: 2,
        depth: 2,
        level_widths: vec![1, 1],
        run_parallel: 1,
        edges: vec![edge(
            "b",
            "a",
            &["a1", "a2", "a3", "a4", "a5", "a6", "a7"],
            None,
        )],
        ..base_shape()
    };

    let lines = shape_lines(&shape);
    assert!(lines.contains(&"  b depends on a: shares a1, a2, a3, a4, a5, +2 more".to_string()));
}

#[test]
fn an_edge_prints_its_reason_beside_it() {
    let shape = PlanShape {
        implementation_stages: 3,
        depth: 3,
        level_widths: vec![1, 1, 1],
        run_parallel: 1,
        edges: vec![
            edge("api", "skeleton", &[], None),
            edge(
                "docs",
                "api",
                &[],
                Some("the docs build reads the registry the api fills"),
            ),
        ],
        ..base_shape()
    };

    let lines = shape_lines(&shape);
    assert!(lines.contains(
        &"  docs depends on api: shares no files (why: the docs build reads the registry the api fills)"
            .to_string()
    ));
    let api_line = lines
        .iter()
        .find(|line| line.contains("api depends on skeleton"))
        .unwrap();
    assert!(!api_line.contains("(why:"), "{api_line}");
}

#[test]
fn a_reason_is_printed_without_control_characters() {
    let shape = PlanShape {
        implementation_stages: 2,
        depth: 2,
        level_widths: vec![1, 1],
        run_parallel: 1,
        edges: vec![edge("b", "a", &[], Some("bad\u{001b}reason"))],
        ..base_shape()
    };

    let lines = shape_lines(&shape);
    let edge_line = lines
        .iter()
        .find(|line| line.contains("b depends on a"))
        .unwrap();
    assert!(!edge_line.contains('\u{001b}'), "{edge_line:?}");
    assert!(edge_line.contains("(why: bad reason)"), "{edge_line:?}");
}

#[test]
fn workers_are_absent_when_no_table_has_a_tier_column() {
    let shape = PlanShape {
        implementation_stages: 1,
        depth: 1,
        level_widths: vec![1],
        run_parallel: 1,
        workers: TierCounts { floor: 0, above: 0 },
        ..base_shape()
    };

    let lines = shape_lines(&shape);
    assert!(
        !lines.iter().any(|line| line.starts_with("Workers:")),
        "{lines:?}"
    );
}

#[test]
fn a_reason_is_printed_without_bidi_override_characters() {
    let shape = PlanShape {
        implementation_stages: 2,
        depth: 2,
        level_widths: vec![1, 1],
        run_parallel: 1,
        edges: vec![edge("b", "a", &[], Some("bad\u{202e}reason"))],
        ..base_shape()
    };
    let lines = shape_lines(&shape);
    let edge_line = lines.iter().find(|l| l.contains("b depends on a")).unwrap();
    assert!(!edge_line.contains('\u{202e}'), "{edge_line:?}");
}
