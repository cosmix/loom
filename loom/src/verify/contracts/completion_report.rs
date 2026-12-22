//! What the contract check at completion found (`completion::run`), and the
//! failure text with the way out of each failure.

use crate::context::render::render_excerpt_block;
use crate::verify::completion::CONTRACTS_LABEL;
use anyhow::{bail, Result};
use std::ops::Range;

pub const OUTPUT_LABEL: &str = "Output of the failing run, quoted as data:";
const COMPLETION_OUTPUT_BUDGET_BYTES: usize = 5_120;
/// The window `child_complete::summarized_outcome` keeps of a completion
/// check's error (`head_and_tail(text, 2048, 6016)`): a longer error loses its
/// middle, where the failure lines sit. Revisit when those numbers change.
const COMPLETION_ERROR_WINDOW_BYTES: usize = 2_048 + 6_016;
/// Room kept for the `✗ contracts: ` prefix and rounding of the window cut.
const WINDOW_MARGIN_BYTES: usize = 256;
/// The words the guidance text opens with: where `without_output` stops.
const GUIDANCE_LEAD: &str = "Each frozen contract file must keep its frozen content:";
/// Less room than this holds no useful output block.
const MIN_BLOCK_ROOM_BYTES: usize = 256;

/// What the contract check found: the frozen files that are not as the
/// freeze (or a trial) expects, and every contract's verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractCheck {
    pub drift: Vec<String>,
    pub contracts: Vec<ContractVerdict>,
}

/// One contract's failures, none when it passes, and the environment marker
/// (`environment::environment_marker`) its failing run printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractVerdict {
    pub id: String,
    pub failures: Vec<String>,
    pub marker: Option<&'static str>,
    /// The bounded, sanitized excerpt of the failing run's output (`failure_excerpt`).
    pub output: Option<String>,
}

impl ContractVerdict {
    /// What `loom check` records for this contract.
    pub fn failure_summary(&self) -> String {
        let mut text = if self.failures.is_empty() {
            format!("contract '{}' passes", self.id)
        } else {
            self.failures.join("\n")
        };
        if let Some(marker) = self.marker {
            text.push_str(&format!("\nThe output names a restriction of the confined runner ('{marker}'): advice only, it changes no result."));
        }
        if !self.failures.is_empty() {
            if let Some(output) = &self.output {
                text.push_str(&format!(
                    "\n{OUTPUT_LABEL}\n{}",
                    render_excerpt_block(output).trim_end_matches('\n')
                ));
            }
        }
        text
    }
}

/// What the label of one contract's outcome starts with, before its id.
const CONTRACT_LABEL_PREFIX: &str = "contract:";

/// The label of contract `id`'s outcome, and the key of its recorded result.
pub(crate) fn contract_label(id: &str) -> String {
    format!("{CONTRACT_LABEL_PREFIX}{id}")
}

/// The label of a contract check's outcome: one `contract:<id>` per contract,
/// or the completion check's `contracts` outcome.
pub fn is_contract_label(label: &str) -> bool {
    label.starts_with(CONTRACT_LABEL_PREFIX) || label == CONTRACTS_LABEL
}

/// A contract summary's output blocks: from the first block's `contract '<id>':`
/// header (or its label line when it has none) to the end of the last closing
/// fence. `None` when the summary quotes no output. A block left open runs to the
/// end of the text.
pub fn output_span(summary: &str) -> Option<Range<usize>> {
    let lines = numbered_lines(summary);
    let mut label = lines.iter().position(|(_, line)| *line == OUTPUT_LABEL)?;
    let is_header = |line: &str| line.starts_with("contract '") && line.ends_with("':");
    let first = match label.checked_sub(1) {
        Some(before) if is_header(lines[before].1) => before,
        _ => label,
    };
    loop {
        let fence = lines
            .get(label + 1)
            .map(|(_, line)| &line[..line.len() - line.trim_start_matches('`').len()])
            .filter(|fence| fence.len() >= 3);
        let closing = fence.and_then(|fence| {
            let rest = lines.get(label + 2..)?;
            Some(label + 2 + rest.iter().position(|(_, line)| *line == fence)?)
        });
        let Some(closing) = closing else {
            return Some(lines[first].0..summary.len());
        };
        let end = lines.get(closing + 1).map_or(summary.len(), |(at, _)| *at);
        match (lines.get(closing + 1), lines.get(closing + 2)) {
            (Some((_, header)), Some((_, next))) if is_header(header) && *next == OUTPUT_LABEL => {
                label = closing + 2;
            }
            _ => return Some(lines[first].0..end),
        }
    }
}

/// Each line of `text` without its newline, with the byte offset it starts at.
fn numbered_lines(text: &str) -> Vec<(usize, &str)> {
    let mut at = 0;
    text.split_inclusive('\n')
        .map(|line| {
            let start = at;
            at += line.len();
            (start, line.trim_end_matches('\n'))
        })
        .collect()
}

/// A contract outcome's failure text: the summary up to its output blocks, or up
/// to the pointer that stands for them, or up to the guidance and environment
/// text of the completion check, with trailing whitespace trimmed. The same
/// whether the blocks were kept, dropped for the pointer or never there.
pub fn without_output(summary: &str) -> &str {
    let cut = output_span(summary)
        .map(|span| span.start)
        .or_else(|| {
            numbered_lines(summary)
                .into_iter()
                .find(|(_, line)| is_omitted_line(line) || line.starts_with(GUIDANCE_LEAD))
                .map(|(at, _)| at)
        })
        .unwrap_or(summary.len());
    summary[..cut].trim_end()
}

/// How the pointer that stands for dropped output blocks reads after its count.
const OMITTED_CUE: &str = " failing contracts omitted; run `loom check ";

fn is_omitted_line(line: &str) -> bool {
    line.starts_with("output of ") && line.contains(OMITTED_CUE)
}

/// The output of `count` failing contracts left out of the error, and where to
/// read it. `all` names the case where no block fit at all.
fn omitted_line(count: usize, all: bool, stage_id: &str) -> String {
    let more = if all { "" } else { " more" };
    format!(
        "output of {count}{more}{OMITTED_CUE}{stage_id} --contracts` for each contract's output.\n"
    )
}

/// The failing contracts' output blocks, whole fenced units that together stay
/// within `room` bytes. Without room for a useful block, only the pointer.
fn output_blocks(contracts: &[ContractVerdict], room: usize, stage_id: &str) -> String {
    let outputs: Vec<_> = contracts
        .iter()
        .filter(|c| !c.failures.is_empty() && c.output.is_some())
        .collect();
    if outputs.is_empty() {
        return String::new();
    }
    if room < MIN_BLOCK_ROOM_BYTES {
        return omitted_line(outputs.len(), true, stage_id);
    }
    let mut result = String::new();
    for (index, contract) in outputs.iter().enumerate() {
        let block = render_excerpt_block(contract.output.as_deref().unwrap());
        let block = format!("contract '{}':\n{OUTPUT_LABEL}\n{block}", contract.id);
        let rest = outputs.len() - index - 1;
        let reserve = if rest == 0 {
            0
        } else {
            omitted_line(rest, false, stage_id).len()
        };
        if result.len() + block.len() + reserve > room {
            let dropped = outputs.len() - index;
            result.push_str(&omitted_line(dropped, index == 0, stage_id));
            break;
        }
        result.push_str(&block);
    }
    result
}

impl ContractCheck {
    pub fn passed(&self) -> bool {
        self.drift.is_empty() && self.contracts.iter().all(|c| c.failures.is_empty())
    }

    /// `Ok` on a pass, else every failure with the way out of each.
    pub fn into_result(self, stage_id: &str) -> Result<()> {
        if self.passed() {
            return Ok(());
        }
        let markers: Vec<String> = self
            .contracts
            .iter()
            .filter_map(|c| {
                c.marker
                    .map(|marker| format!("'{marker}' (contract '{}')", c.id))
            })
            .collect();
        let environment = if markers.is_empty() {
            String::new()
        } else {
            format!(
                "\nThe failing output names a restriction of the confined runner: {}. \
                 This is advice and changes no result.",
                markers.join(", ")
            )
        };
        let mut failures = self.drift.clone();
        failures.extend(self.contracts.iter().flat_map(|c| c.failures.clone()));
        let head = format!(
            "contract check failed for stage '{stage_id}':\n  - {}\n",
            failures.join("\n  - ")
        );
        let guidance = guidance(stage_id);
        // The output blocks get what the window leaves after every other part.
        let fixed = head.len() + guidance.len() + environment.len();
        let room = COMPLETION_ERROR_WINDOW_BYTES
            .saturating_sub(WINDOW_MARGIN_BYTES + fixed)
            .min(COMPLETION_OUTPUT_BUDGET_BYTES);
        let output = output_blocks(&self.contracts, room, stage_id);
        bail!("{head}{output}{guidance}{environment}")
    }
}

/// The way out of a failing contract check, for the stage `stage_id`.
pub fn guidance(stage_id: &str) -> String {
    format!(
        "{GUIDANCE_LEAD} restore it with \
         `loom stage contracts restore {stage_id}`. A failing contract needs an implementation \
         that passes it. When it fails for a reason no implementation can change (the test \
         needs something the confined runner lacks), write a replacement outside the \
         worktree, run `loom check {stage_id} --contracts --replacement <frozen-file>=<path>`, \
         and once that passes file one `loom stage dispute-contract {stage_id} --replacement <frozen-file>=<path> --reason ...` (loom adds every contract the replaced file holds). A contract \
         module must be declared by a plain `mod` item, and its chain files must not be \
         cfg'd out."
    )
}
