use std::fmt;

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;

/// Errors locating the delimiters of YAML frontmatter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontmatterError {
    NoOpening,
    Unclosed,
}

impl fmt::Display for FrontmatterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoOpening => "No frontmatter delimiter found at start of content",
            Self::Unclosed => "Frontmatter not properly closed with ---",
        })
    }
}

impl std::error::Error for FrontmatterError {}

/// Parse a type from markdown content with YAML frontmatter
///
/// Generic function that extracts YAML frontmatter and deserializes it into the target type.
///
/// # Example
///
/// ```text
/// let stage: Stage = parse_from_markdown(&content, "Stage")?;
/// let session: Session = parse_from_markdown(&content, "Session")?;
/// ```
///
/// # Errors
///
/// Returns an error if frontmatter extraction fails or YAML deserialization fails.
pub fn parse_from_markdown<T: DeserializeOwned>(content: &str, type_name: &str) -> Result<T> {
    let raw = extract_frontmatter_raw(content)?;
    crate::yaml::from_str(raw)
        .with_context(|| format!("Failed to parse {type_name} from frontmatter"))
}

/// Extract a single field value from YAML frontmatter
///
/// This is a convenience function for extracting simple scalar values from frontmatter
/// without needing to deserialize the entire structure.
///
/// # Example
///
/// ```text
/// let stage_id = extract_frontmatter_field(&content, "stage_id")?;
/// let status = extract_frontmatter_field(&content, "status")?;
/// ```
///
/// Returns `None` if:
/// - The field is not found
/// - The field value is `null`, `~`, or empty
///
/// # Errors
///
/// Returns an error if frontmatter extraction fails.
pub fn extract_frontmatter_field(content: &str, field: &str) -> Result<Option<String>> {
    let yaml = extract_yaml_frontmatter(content)?;

    // Navigate to the field in the YAML value
    let value = match &yaml[field] {
        serde_json::Value::Null => return Ok(None),
        serde_json::Value::String(s) if s.is_empty() => return Ok(None),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        _ => return Ok(None),
    };

    Ok(Some(value))
}

/// Extract the raw frontmatter text (without delimiters) from markdown content.
///
/// Matches the closing `---` at the same indentation as the opening delimiter,
/// so `---` inside YAML block scalars (which are indented) are not mistaken for
/// the closing delimiter.
///
/// # Returns
///
/// A `&str` slice of the YAML text between the two `---` delimiters.
///
/// # Errors
///
/// Returns an error if:
/// - Content is empty or missing opening `---`
/// - Closing `---` (at the same indentation) is not found
pub fn extract_frontmatter_raw(content: &str) -> Result<&str> {
    split_frontmatter_raw(content).map(|(yaml, _)| yaml)
}

/// Split at exact `---` delimiter lines with matching indentation and optional trailing whitespace.
pub(crate) fn split_frontmatter_raw(content: &str) -> Result<(&str, &str)> {
    // Editors on Windows prepend a byte-order mark; it is not part of the delimiter line.
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let first_newline = content.find('\n').unwrap_or(content.len());
    let first_line = &content[..first_newline];
    if first_line.trim() != "---" {
        return Err(FrontmatterError::NoOpening.into());
    }

    let opening_indent = first_line.len() - first_line.trim_start().len();

    let body_start = if first_newline < content.len() {
        first_newline + 1
    } else {
        return Err(FrontmatterError::Unclosed.into());
    };

    let mut closing_start = body_start;
    for line in content[body_start..].split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.trim_end() == "---" && line.len() - trimmed.len() == opening_indent {
            return Ok((
                &content[body_start..closing_start],
                &content[closing_start + line.len()..],
            ));
        }
        closing_start += line.len();
    }
    Err(FrontmatterError::Unclosed.into())
}

/// Extract YAML frontmatter from markdown content and deserialize it.
///
/// Delegates to [`extract_frontmatter_raw`] for the indentation-aware extraction,
/// then parses the resulting text as YAML.
///
/// # Errors
///
/// Returns an error if frontmatter extraction fails or YAML cannot be parsed.
pub fn extract_yaml_frontmatter(content: &str) -> Result<serde_json::Value> {
    let yaml_content = extract_frontmatter_raw(content)?;
    crate::yaml::from_str(yaml_content).context("Failed to parse YAML frontmatter")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leading_byte_order_mark_is_skipped() {
        let split = split_frontmatter_raw("\u{FEFF}---\nname: x\n---\nbody").unwrap();
        assert_eq!(split, ("name: x\n", "body"));
    }

    #[test]
    fn a_byte_order_mark_that_is_not_first_is_not_stripped() {
        assert!(split_frontmatter_raw("\n\u{FEFF}---\nname: x\n---\nbody").is_err());
        assert!(split_frontmatter_raw("\u{FEFF}\u{FEFF}---\nname: x\n---\nbody").is_err());
    }

    #[test]
    fn test_extract_valid_frontmatter() {
        let content = r#"---
status: Pending
name: Test Stage
---
# Markdown content
More content here"#;

        let result = extract_yaml_frontmatter(content);
        assert!(result.is_ok());

        let yaml = result.unwrap();
        assert_eq!(yaml["status"].as_str(), Some("Pending"));
        assert_eq!(yaml["name"].as_str(), Some("Test Stage"));
    }

    #[test]
    fn test_extract_missing_opening_delimiter() {
        let content = "No frontmatter here\n# Just markdown";
        let result = extract_yaml_frontmatter(content);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("No frontmatter delimiter"));
    }

    #[test]
    fn test_extract_missing_closing_delimiter() {
        let content = "---\nstatus: Pending\n# No closing delimiter";
        let result = extract_yaml_frontmatter(content);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("not properly closed"));
    }

    #[test]
    fn test_extract_empty_content() {
        let content = "";
        let result = extract_yaml_frontmatter(content);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_invalid_yaml() {
        let content = r#"---
invalid: yaml: syntax: error
---
# Content"#;
        let result = extract_yaml_frontmatter(content);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Failed to parse YAML"));
    }

    #[test]
    fn test_extract_with_embedded_delimiter_in_block_scalar() {
        // Test that `---` inside a YAML block scalar (indented) is not treated as closing delimiter
        let content = r#"---
id: test-stage
description: |
  Some description with example:

  ---
  name: example
  ---

  More text here.
status: completed
---
# Markdown content"#;

        let result = extract_yaml_frontmatter(content);
        assert!(result.is_ok(), "Failed to parse: {:?}", result.err());

        let yaml = result.unwrap();
        assert_eq!(yaml["id"].as_str(), Some("test-stage"));
        assert_eq!(yaml["status"].as_str(), Some("completed"));
        // Verify description contains the embedded ---
        let desc = yaml["description"].as_str().unwrap();
        assert!(
            desc.contains("---"),
            "Description should contain embedded ---"
        );
    }

    #[test]
    fn test_extract_with_whitespace_in_delimiters() {
        let content = r#"  ---
status: Ready
  ---
# Content"#;

        let result = extract_yaml_frontmatter(content);
        assert!(result.is_ok());
    }

    #[test]
    fn test_extract_frontmatter_field_string() {
        let content = r#"---
id: session-123
stage_id: my-stage
pid: 12345
status: running
---
# Content"#;

        assert_eq!(
            extract_frontmatter_field(content, "id").unwrap(),
            Some("session-123".to_string())
        );
        assert_eq!(
            extract_frontmatter_field(content, "stage_id").unwrap(),
            Some("my-stage".to_string())
        );
        assert_eq!(
            extract_frontmatter_field(content, "pid").unwrap(),
            Some("12345".to_string())
        );
        assert_eq!(
            extract_frontmatter_field(content, "status").unwrap(),
            Some("running".to_string())
        );
    }

    #[test]
    fn test_extract_frontmatter_field_nonexistent() {
        let content = r#"---
id: test
---
# Content"#;

        assert_eq!(
            extract_frontmatter_field(content, "nonexistent").unwrap(),
            None
        );
    }

    #[test]
    fn test_extract_frontmatter_field_null_values() {
        let content = r#"---
id: session-123
stage_id: null
pid: ~
empty_field:
---
# Content"#;

        assert_eq!(
            extract_frontmatter_field(content, "stage_id").unwrap(),
            None
        );
        assert_eq!(extract_frontmatter_field(content, "pid").unwrap(), None);
        assert_eq!(
            extract_frontmatter_field(content, "empty_field").unwrap(),
            None
        );
    }

    #[test]
    fn test_extract_frontmatter_field_bool_and_number() {
        let content = r#"---
merged: true
count: 42
---
# Content"#;

        assert_eq!(
            extract_frontmatter_field(content, "merged").unwrap(),
            Some("true".to_string())
        );
        assert_eq!(
            extract_frontmatter_field(content, "count").unwrap(),
            Some("42".to_string())
        );
    }

    #[test]
    fn test_extract_frontmatter_raw_basic() {
        let content = "---\nkey: value\nstatus: Pending\n---\n# Content";
        let raw = extract_frontmatter_raw(content).unwrap();
        assert_eq!(raw, "key: value\nstatus: Pending\n");
    }

    #[test]
    fn split_requires_exact_delimiters() {
        for delimiter in ["----", "---x", "--- # c"] {
            assert!(split_frontmatter_raw(&format!("{delimiter}\nkey: value\n---")).is_err());
            let yaml = format!("key: value\n{delimiter}\n");
            let content = format!("---\n{yaml}---  \r\nbody\n");
            assert_eq!(
                split_frontmatter_raw(&content).unwrap(),
                (yaml.as_str(), "body\n")
            );
        }
    }

    #[test]
    fn test_extract_frontmatter_raw_embedded_delimiter() {
        // --- inside a block scalar must not be treated as the closing delimiter
        let content = "---\ndesc: |\n  ---\n  inner\n  ---\nstatus: ok\n---\n# body";
        let (raw, body) = split_frontmatter_raw(content).unwrap();
        assert!(raw.contains("inner"));
        assert!(raw.contains("status: ok"));
        assert_eq!(body, "# body");
    }

    #[test]
    fn test_extract_frontmatter_raw_no_opening() {
        let result = extract_frontmatter_raw("no frontmatter\n---\nfoo");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("No frontmatter"));
    }

    #[test]
    fn test_extract_frontmatter_raw_no_closing() {
        let result = extract_frontmatter_raw("---\nkey: value\n# no close");
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("not properly closed"));
    }

    #[test]
    fn test_extract_frontmatter_raw_empty() {
        let result = extract_frontmatter_raw("");
        assert!(result.is_err());
    }
}
