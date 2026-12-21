//! The plan-shape block of `loom plan verify`.

use colored::Colorize;

use crate::plan::schema::PlanShape;
use crate::utils::text::single_line;

/// Shared entries shown per edge before the list is cut.
const SHARED_SHOWN: usize = 5;

/// Print the block after the stage levels; nothing when the plan has no shape.
pub(super) fn print_shape(shape: Option<&PlanShape>) {
    let Some(shape) = shape else { return };
    println!("{}", "Plan shape".bold());
    for line in shape_lines(shape) {
        println!("  {line}");
    }
    println!();
}

/// The block's lines without the heading and the common two-space indent; an edge line
/// carries two spaces of its own.
pub(super) fn shape_lines(shape: &PlanShape) -> Vec<String> {
    let mut lines = vec![format!(
        "Implementation stages: {}",
        shape.implementation_stages
    )];
    if shape.implementation_stages > 0 {
        let widths: Vec<String> = shape.level_widths.iter().map(usize::to_string).collect();
        lines.push(format!("Depth: {}", shape.depth));
        lines.push(format!("Width by level: {}", widths.join(", ")));
        lines.push(format!(
            "loom run -p {} runs the widest level at once (default: {})",
            shape.run_parallel, shape.default_parallel
        ));
        lines.extend(edge_lines(shape));
    }
    let workers = shape.workers;
    if workers.floor + workers.above > 0 {
        lines.push(format!(
            "Workers: {} on a floor lane, {} above it",
            workers.floor, workers.above
        ));
    }
    lines
}

fn edge_lines(shape: &PlanShape) -> Vec<String> {
    if shape.edges.is_empty() {
        return vec!["Edges between implementation stages: none".to_string()];
    }
    let mut lines = vec!["Edges between implementation stages:".to_string()];
    for edge in &shape.edges {
        lines.push(format!(
            "  {} depends on {}: {}{}",
            edge.stage,
            edge.depends_on,
            shared_text(&edge.shared),
            why_text(edge.why.as_deref())
        ));
    }
    lines
}

/// The reason of an edge, printed beside it; control and format characters of the plan text are removed.
fn why_text(why: Option<&str>) -> String {
    match why {
        Some(reason) => format!(" (why: {})", single_line(reason)),
        None => String::new(),
    }
}

fn shared_text(shared: &[String]) -> String {
    if shared.is_empty() {
        return "shares no files".to_string();
    }
    let shown = shared
        .iter()
        .take(SHARED_SHOWN)
        .map(|entry| single_line(entry))
        .collect::<Vec<_>>()
        .join(", ");
    match shared.len().saturating_sub(SHARED_SHOWN) {
        0 => format!("shares {shown}"),
        more => format!("shares {shown}, +{more} more"),
    }
}
