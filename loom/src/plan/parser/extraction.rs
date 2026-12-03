//! Markdown and YAML extraction utilities

use anyhow::{bail, Result};
use std::ops::Range;

/// Byte ranges within plan content for the loom-METADATA section and the
/// YAML fenced block inside it.
///
/// The `metadata_block_range` covers from the start of `<!-- loom METADATA`
/// up to (but not including) the start of `<!-- END loom METADATA` marker.
///
/// The `yaml_fence_range` covers from the opening backticks of the YAML
/// fence to (but not including) the closing fence line.
/// The body of the YAML (excluding the `yaml` language hint after the
/// opening fence and excluding the closing fence) is what `yaml` returns.
#[derive(Debug, Clone)]
pub struct ExtractedMetadata {
    /// The trimmed YAML content (same as the legacy `extract_yaml_metadata`).
    pub yaml: String,
    /// Byte range of the entire metadata block (from `<!-- loom METADATA`
    /// through `<!-- END loom METADATA` — exclusive of the END marker).
    pub metadata_block_range: Range<usize>,
    /// Byte range covering the opening fence through (but not including)
    /// the closing fence of the YAML code block.
    pub yaml_fence_range: Range<usize>,
}

/// Extract plan name from first H1 header
pub fn extract_plan_name(content: &str) -> Result<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("# ") {
            let name = trimmed.trim_start_matches("# ").trim();
            // Strip a leading "PLAN:" / "Plan:" / "plan:" prefix so we don't
            // end up rendering "Plan: Plan: Foo" downstream.
            let lower = name.to_ascii_lowercase();
            let name = if let Some(rest) = lower.strip_prefix("plan:") {
                let stripped_len = name.len() - rest.len();
                name[stripped_len..].trim()
            } else {
                name
            };
            return Ok(name.to_string());
        }
    }
    bail!("No H1 header found in plan document")
}

/// Extract YAML content from metadata block.
///
/// Thin shim around [`extract_yaml_metadata_with_ranges`] that returns only
/// the YAML body.
pub fn extract_yaml_metadata(content: &str) -> Result<String> {
    Ok(extract_yaml_metadata_with_ranges(content)?.yaml)
}

/// Extract YAML content from a plan's metadata block AND report the byte
/// ranges that anchor the metadata block and YAML fence within `content`.
///
/// Used by the runtime plan-amendment path so we can splice an amended YAML
/// body back into the markdown without touching surrounding human-readable
/// prose. The ranges are byte offsets into `content` as it was passed in
/// — preserving CRLF, indentation, and trailing whitespace byte-for-byte.
///
/// Handles:
/// - Variable-length backtick fences (```, ````, ...).
/// - Repeated `<!-- loom METADATA-like` strings in prose: only the FIRST
///   START marker and the FIRST END marker AFTER it are used. A string
///   like "the loom METADATA block" inside the human-readable section does
///   NOT match because it lacks the leading `<!-- `.
/// - CRLF line endings (no byte-level rewrites of `\r\n`).
pub fn extract_yaml_metadata_with_ranges(content: &str) -> Result<ExtractedMetadata> {
    // Find the metadata markers
    let start_marker = "<!-- loom METADATA";
    let end_marker = "<!-- END loom METADATA";

    let start_pos = content
        .find(start_marker)
        .ok_or_else(|| anyhow::anyhow!("No loom METADATA block found"))?;

    // The END marker must appear AFTER the START marker. `find` from the
    // tail of `start_pos` guarantees this and avoids picking up a stray
    // END marker that appears earlier in prose.
    let end_pos_rel = content[start_pos..]
        .find(end_marker)
        .ok_or_else(|| anyhow::anyhow!("No END loom METADATA marker found"))?;
    let end_pos = start_pos + end_pos_rel;

    if end_pos == start_pos {
        bail!("Invalid metadata block: END marker at START position");
    }

    let metadata_section = &content[start_pos..end_pos];

    // Find YAML code block within metadata section
    // Support variable-length backtick fences (```, ````, etc.)
    let (yaml_start_in_section, fence_len) = find_yaml_fence(metadata_section)
        .ok_or_else(|| anyhow::anyhow!("No ```yaml block in metadata"))?;

    let yaml_content_start_in_section = yaml_start_in_section + fence_len + "yaml".len();

    let yaml_body_end_in_section = super::fence::find_closing_fence(
        metadata_section,
        yaml_content_start_in_section,
        fence_len,
    )
    .ok_or_else(|| anyhow::anyhow!("No closing {} for YAML block", "`".repeat(fence_len)))?;
    let yaml_content = &metadata_section[yaml_content_start_in_section..yaml_body_end_in_section];

    // Absolute byte ranges in `content`:
    // - metadata_block_range: [start_pos, end_pos)
    // - yaml_fence_range: opening fence through (exclusive of) closing fence
    let yaml_fence_start_abs = start_pos + yaml_start_in_section;
    let yaml_fence_end_abs = start_pos + yaml_body_end_in_section;

    Ok(ExtractedMetadata {
        yaml: yaml_content.trim().to_string(),
        metadata_block_range: start_pos..end_pos,
        yaml_fence_range: yaml_fence_start_abs..yaml_fence_end_abs,
    })
}

/// Find the start of a YAML code fence and return (position, fence_length)
/// Supports ```, ````, ````` etc.
/// Returns (byte_position, byte_length) for consistent byte-based indexing
fn find_yaml_fence(content: &str) -> Option<(usize, usize)> {
    let mut pos = 0;
    while pos < content.len() {
        if let Some(backtick_start) = content[pos..].find('`') {
            let abs_start = pos + backtick_start;
            // Count consecutive backticks using bytes (backticks are ASCII, 1 byte each)
            // This keeps everything in byte positions for safe string slicing
            let fence_len = content[abs_start..]
                .bytes()
                .take_while(|&b| b == b'`')
                .count();

            if fence_len >= 3 {
                // Check if followed by "yaml"
                let after_fence = abs_start + fence_len;
                if content[after_fence..].starts_with("yaml") {
                    return Some((abs_start, fence_len));
                }
            }
            pos = abs_start + fence_len.max(1);
        } else {
            break;
        }
    }
    None
}

#[cfg(test)]
#[path = "extraction_tests.rs"]
mod tests;
