//! Failure output formatting for `wait_report`: neutralizes terminal controls
//! and bounds acceptance log excerpts within the report's budget.

use std::fmt::Write as _;
use std::path::Path;

use super::super::excerpt::{read_head_and_tail, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES};
use super::super::store_fs::{open_root, refuse_unsafe};
use super::super::CriterionOutcome;
use super::absolute;
use crate::context::untrusted::terminal_safe;
use crate::verify::contracts::completion::{is_contract_label, output_span};
use crate::verify::criteria::output::summary_head;

const EXCERPT_BYTES: usize = EXCERPT_HEAD_BYTES + EXCERPT_TAIL_BYTES;

pub(super) fn write_failure(
    text: &mut String,
    work_dir: &Path,
    dir: &Path,
    (stage_id, outcome): (&str, &CriterionOutcome),
    remaining: &mut usize,
) {
    let summary = terminal_safe(outcome.summary.trim_end());
    let summary = if is_contract_label(&outcome.label) {
        charge_contract_output(summary, stage_id, remaining)
    } else {
        summary
    };
    let Some(log) = &outcome.log else {
        let _ = writeln!(text, "{summary}");
        return;
    };
    let path = absolute(dir, log);
    let path_display = path.display();
    if !outcome.label.starts_with("acceptance-") {
        let _ = writeln!(text, "{summary}\nfull log: {path_display}");
        return;
    }
    let first = summary.lines().next().unwrap_or_default();
    if *remaining == 0 {
        let _ = writeln!(text, "{first}\n    full log: {path_display}");
        return;
    }
    let Some((excerpt, len)) = acceptance_excerpt(work_dir, dir, log) else {
        let _ = writeln!(text, "{summary}\n    full log: {path_display}");
        return;
    };
    // The omission marker is not log content: charging it would leave room for
    // two full excerpts in a budget sized for three.
    let bytes = excerpt.len().min(EXCERPT_BYTES);
    if bytes > *remaining {
        let _ = writeln!(text, "{first}\n    full log: {path_display}");
        return;
    }
    *remaining -= bytes;
    let _ = writeln!(text, "{}", summary_head(&summary));
    write_output(text, &path, &excerpt, len);
}

/// A contract summary whose quoted output blocks are charged against the report's
/// excerpt budget. Blocks that do not fit are replaced by a pointer; the failure
/// lines before them and the text after them (the completion check's guidance
/// and environment advice) are always kept.
fn charge_contract_output(summary: String, stage_id: &str, remaining: &mut usize) -> String {
    let Some(span) = output_span(&summary) else {
        return summary;
    };
    if span.len() <= *remaining {
        *remaining -= span.len();
        return summary;
    }
    let mut text = format!(
        "{}output omitted to keep the report short; run: loom check {stage_id} --contracts",
        &summary[..span.start]
    );
    let tail = &summary[span.end..];
    if !tail.is_empty() {
        text.push('\n');
        text.push_str(tail);
    }
    text
}

fn write_output(text: &mut String, path: &Path, excerpt: &str, len: u64) {
    let path = path.display();
    if len > EXCERPT_BYTES as u64 {
        let _ = writeln!(
            text,
            "    output (first {EXCERPT_HEAD_BYTES} and last {EXCERPT_TAIL_BYTES} of \
             {len} bytes; full log: {path}):"
        );
    } else {
        let _ = writeln!(text, "    output (full log: {path}):");
    }
    let excerpt = terminal_safe(excerpt);
    for line in excerpt.lines() {
        let _ = writeln!(text, "    {line}");
    }
}

fn acceptance_excerpt(work_dir: &Path, dir: &Path, log: &str) -> Option<(String, u64)> {
    let index = log.strip_prefix("acceptance-")?.strip_suffix(".log")?;
    index.parse::<usize>().ok()?;
    let path = dir.join(log);
    let relative = path.strip_prefix(work_dir).ok()?;
    refuse_unsafe(&open_root(work_dir).ok()?, relative).ok()?;
    read_head_and_tail(&path, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES).ok()
}

#[cfg(test)]
#[path = "failure_tests.rs"]
mod tests;
