//! The Tier cell of a worker table: a row above the floor lanes states why.
use super::{worker_rows, WorkerRow};
use crate::plan::schema::StageDefinition;

const FLOOR_TIERS: [&str; 10] = [
    "haiku",
    "codex terra",
    "codex luna",
    "agy helium",
    "terra",
    "luna",
    "gpt-6.1-terra",
    "gpt-6-luna",
    "gemini-helium",
    "loom-software-developer",
];

struct Tier {
    text: String,
    floor: bool,
    why: bool,
}

fn parse_tier(cell: &str) -> Tier {
    let (head, why) = split_why(cell.trim());
    let text = strip_note(head)
        .trim()
        .trim_matches('`')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let floor = FLOOR_TIERS.contains(&text.to_ascii_lowercase().as_str());
    Tier { text, floor, why }
}

fn split_why(cell: &str) -> (&str, bool) {
    // ASCII lowercase preserves byte offsets into the original UTF-8 string.
    let Some(at) = cell.to_ascii_lowercase().find("(why:") else {
        return (cell, false);
    };
    let Some(reason) = cell[at + "(why:".len()..].strip_suffix(')') else {
        return (cell, false);
    };
    (&cell[..at], !reason.trim().is_empty() && balanced(reason))
}

/// True when every ')' closes a '(' of the reason itself, so the reason runs to the cell's last paren.
fn balanced(reason: &str) -> bool {
    let mut depth = 0usize;
    for c in reason.chars() {
        match c {
            '(' => depth += 1,
            ')' => match depth.checked_sub(1) {
                Some(d) => depth = d,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0
}

/// `effort <level>` or `loom-<agent>`: the only notes that may follow a tier.
fn is_note(note: &str) -> bool {
    let mut words = note.split_whitespace();
    match (words.next(), words.next(), words.next()) {
        (Some("effort"), Some(_), None) => true,
        (Some(agent), None, None) => agent.starts_with("loom-") && agent.len() > "loom-".len(),
        _ => false,
    }
}

fn strip_note(head: &str) -> &str {
    let head = head.trim_end();
    if let Some(inner) = head.strip_suffix(')') {
        if let Some(open) = inner.rfind('(') {
            let note = inner[open + 1..].trim().to_ascii_lowercase();
            if is_note(&note) {
                return &inner[..open];
            }
        }
    }
    head
}

fn stage_rows(stage: &StageDefinition) -> Vec<WorkerRow> {
    stage
        .description
        .as_deref()
        .map(worker_rows)
        .unwrap_or_default()
}

/// Warn once per row above the floor lanes that has no reason.
pub fn check_worker_tiers(stages: &[StageDefinition]) -> Vec<String> {
    let mut warnings = Vec::new();
    for stage in stages {
        for row in stage_rows(stage) {
            if let Some(cell) = row.tier {
                let tier = parse_tier(&cell);
                if !tier.floor && !tier.why {
                    warnings.push(format!(
                        "Stage '{}': worker '{}' runs on '{}', above the floor lanes (haiku, codex terra, codex luna, agy helium), and its Tier cell has no '(why: <reason>)'; name in it the open decision, the cross-module invariant, or the concurrency or security risk that moved the row up",
                        stage.id, row.worker, tier.text
                    ));
                }
            }
        }
    }
    warnings
}

/// Count floor rows and rows above the floor across all stages.
pub fn worker_tier_counts(stages: &[StageDefinition]) -> (usize, usize) {
    let mut counts = (0, 0);
    for stage in stages {
        for row in stage_rows(stage) {
            if let Some(cell) = row.tier {
                if parse_tier(&cell).floor {
                    counts.0 += 1;
                } else {
                    counts.1 += 1;
                }
            }
        }
    }
    counts
}

#[cfg(test)]
#[path = "tier_tests.rs"]
mod tests;
