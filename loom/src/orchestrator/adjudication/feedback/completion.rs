//! The completion failures a verdict's hand-back appends to the round's
//! feedback, and the bound every failure text passes through.

use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

use super::section::MAX_FEEDBACK_BYTES;
use super::{feedback_path, open_feedback};
use crate::context::format_chars::is_format;
use crate::models::dispute::{
    strip_control, tail_to_byte_limit, truncate_to_byte_limit, FAILURE_OUTPUT_MAX_BYTES,
};

/// Failure lines the completion section lists before it summarises the rest.
const MAX_COMPLETION_FAILURES: usize = 20;
/// Byte cap of a failure's first line, which names the check and its command.
const MAX_FAILURE_HEAD_BYTES: usize = 300;
/// The completion section stops listing failures past this many bytes, so it
/// cannot push the round's earlier notices out of the feedback file.
const MAX_COMPLETION_BYTES: usize = MAX_FEEDBACK_BYTES / 2;

/// A failure's text as feedback or a reason shows it: control and Unicode
/// format characters dropped (newlines and tabs kept), the first line cut to
/// `MAX_FAILURE_HEAD_BYTES`, and the rest cut to its last
/// `FAILURE_OUTPUT_MAX_BYTES`, where a test run's failed tests are named.
pub fn bound_failure(failure: &str) -> String {
    let clean: String = strip_control(failure.trim(), &['\n', '\t'])
        .chars()
        .filter(|&character| !is_format(character))
        .collect();
    let (head, rest) = clean.split_once('\n').unwrap_or((clean.as_str(), ""));
    let head = truncate_to_byte_limit(head.trim(), MAX_FAILURE_HEAD_BYTES);
    let rest = tail_to_byte_limit(rest.trim_end(), FAILURE_OUTPUT_MAX_BYTES);
    if rest.trim().is_empty() {
        head
    } else {
        format!("{head}\n{rest}")
    }
}

/// Append what stopped the daemon's completion after a verdict (a failed run
/// or an eligibility error) below the verdict notices, creating the file when
/// missing. Appends nothing for an empty `failures`.
///
/// Each failure is bounded by [`bound_failure`] and bulleted, its output lines
/// indented under the bullet, so command output such as `## heading` never
/// forms a heading and an escape sequence never reaches a terminal raw.
pub fn append_completion_failures(
    work_dir: &Path,
    stage_id: &str,
    failures: &[String],
) -> Result<()> {
    if failures.is_empty() {
        return Ok(());
    }
    let path = feedback_path(work_dir, stage_id);
    open_feedback(&path)?
        .write_all(completion_failures_section(failures).as_bytes())
        .with_context(|| format!("Failed to append to {}", path.display()))
}

fn completion_failures_section(failures: &[String]) -> String {
    let mut body = String::from(
        "\n### Completion after the verdict\n\nThe verdict changed nothing in the plan, so loom \
         tried to complete the stage on the committed tree without a session. It did not \
         complete:\n\n",
    );
    let mut listed = 0;
    for failure in failures.iter().take(MAX_COMPLETION_FAILURES) {
        let bullet = bulleted(&bound_failure(failure));
        if listed > 0 && body.len() + bullet.len() > MAX_COMPLETION_BYTES {
            break;
        }
        body.push_str(&bullet);
        listed += 1;
    }
    if failures.len() > listed {
        body.push_str(&format!(
            "- and {} more; `loom stage complete` lists every failure\n",
            failures.len() - listed
        ));
    }
    body.push_str("\nAction: address these, commit, then run `loom stage complete`.\n");
    body
}

/// `text` as one bullet: its first line after the dash, each further
/// non-empty line indented four spaces so none starts a heading.
fn bulleted(text: &str) -> String {
    let mut lines = text.lines();
    let mut bullet = format!("- {}\n", lines.next().unwrap_or_default());
    for line in lines.filter(|line| !line.trim().is_empty()) {
        bullet.push_str(&format!("    {}\n", line.trim_end()));
    }
    bullet
}
