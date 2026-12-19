//! `attachment` rows: context Claude Code rendered into the prompt, such as
//! hook output, skill listings and file reminders. Only a row with a
//! non-empty `rendered` array reached the model; the other kinds
//! (`prompt_snapshot`, `hook_success`, `deferred_tools_record`, ...) are
//! bookkeeping and are skipped.

use serde_json::Value;

use super::transcript_types::AttachmentEntry;

/// Marker of the Rule 5 subagent preamble, which loom's SubagentStart hook
/// injects as `additionalContext` instead of the prompt.
pub(super) const RULE5_MARKER: &str = "SUBAGENT RESTRICTIONS";

/// The attachment a row carries, placed after `requests_before` non-synthetic
/// requests. The caller applies the `since` cutoff, so that count and the result
/// stay in the same window.
pub(super) fn attachment_entry(value: &Value, requests_before: usize) -> Option<AttachmentEntry> {
    if value.get("type").and_then(Value::as_str) != Some("attachment") {
        return None;
    }
    let kind = value.pointer("/attachment/type")?.as_str()?;
    let chars = rendered_chars(value.get("rendered")?.as_array()?);
    if chars == 0 {
        return None;
    }
    Some(AttachmentEntry {
        requests_before,
        kind: kind.to_owned(),
        chars,
    })
}

/// Whether a row is hook additional context that renders the Rule 5 preamble.
pub(super) fn carries_rule5_preamble(value: &Value) -> bool {
    value.get("type").and_then(Value::as_str) == Some("attachment")
        && value.pointer("/attachment/type").and_then(Value::as_str)
            == Some("hook_additional_context")
        && value
            .get("rendered")
            .and_then(Value::as_array)
            .is_some_and(|rendered| {
                rendered
                    .iter()
                    .filter_map(|item| item.get("content")?.as_str())
                    .any(|content| content.contains(RULE5_MARKER))
            })
}

fn rendered_chars(rendered: &[Value]) -> usize {
    rendered
        .iter()
        .filter_map(|item| item.get("content")?.as_str())
        .map(|content| content.chars().count())
        .sum()
}
