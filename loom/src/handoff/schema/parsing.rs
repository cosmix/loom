//! Handoff document parsing. Documents without version 2 YAML yield `None`.

use super::v2::HandoffV2;
use crate::parser::frontmatter::split_frontmatter_raw;

/// Parse a handoff document, returning `None` if it is not version 2 YAML.
pub fn parse_handoff_document(content: &str) -> Option<HandoffV2> {
    let yaml = extract_yaml_from_handoff(content)?;
    HandoffV2::from_yaml(&yaml).ok()
}

/// Extract YAML content from a handoff file.
///
/// Supports two formats:
/// 1. YAML frontmatter (content between --- markers at start of file)
/// 2. Pure YAML (file starts with "version:")
fn extract_yaml_from_handoff(content: &str) -> Option<String> {
    let trimmed = content.trim();

    if let Ok((yaml, _)) = split_frontmatter_raw(trimmed) {
        return Some(yaml.trim_start().to_string());
    }

    // Check if the file is pure YAML (starts with version:)
    if trimmed.starts_with("version:") {
        return Some(trimmed.to_string());
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parsed_handoff_v2() {
        let yaml = r#"
version: 2
session_id: session-test
stage_id: stage-test
context_tokens: 105000
"#;
        let parsed = parse_handoff_document(yaml);
        assert!(parsed.is_some());
        let v2 = parsed.unwrap();
        assert_eq!(v2.session_id, "session-test");
    }

    #[test]
    fn test_parsed_handoff_with_frontmatter() {
        let content = r#"---
version: 2
session_id: session-fm
stage_id: stage-fm
context_tokens: 120000
---

# Additional markdown content
"#;
        let parsed = parse_handoff_document(content);
        assert!(parsed.is_some());
        let v2 = parsed.unwrap();
        assert_eq!(v2.session_id, "session-fm");
    }

    #[test]
    fn test_extract_yaml_from_handoff_frontmatter() {
        let content = "---\nversion: 2\n---\n# Rest of file";
        let yaml = extract_yaml_from_handoff(content).unwrap();
        assert_eq!(yaml.trim(), "version: 2");
    }

    #[test]
    fn test_extract_yaml_from_handoff_pure_yaml() {
        let content = "version: 2\nsession_id: test";
        let yaml = extract_yaml_from_handoff(content).unwrap();
        assert!(yaml.contains("version: 2"));
    }

    #[test]
    fn test_extract_yaml_from_handoff_prose() {
        let content = "# Handoff\n\nSome prose content";
        assert!(extract_yaml_from_handoff(content).is_none());
    }

    #[test]
    fn frontmatter_requires_exact_unindented_delimiter_lines() {
        let content = "---\r\nversion: 2\r\nsession_id: test\r\nstage_id: test\r\nnotes: |\r\n  ---\r\n  before---after\r\n----\r\n---suffix\r\n---  \r\n# body";
        let yaml = extract_yaml_from_handoff(content).unwrap();
        assert!(yaml.contains("  ---\r\n"));
        assert!(yaml.contains("----\r\n"));
        assert!(yaml.contains("---suffix\r\n"));
        assert!(!yaml.contains("# body"));
    }

    #[test]
    fn missing_closing_delimiter_and_malformed_frontmatter_return_none() {
        for content in [
            "---\nversion: 2\nsession_id: test\nstage_id: test\n",
            "---\nversion: [invalid\n---\n# prose",
            "---suffix\nversion: 2\n---\n",
        ] {
            assert!(parse_handoff_document(content).is_none());
        }
    }

    #[test]
    fn indented_scalar_and_crlf_parse_as_v2() {
        let content = "---\r\nversion: 2\r\nsession_id: test\r\nstage_id: test\r\ncontext_tokens: 0\r\ncompleted_tasks:\r\n  - description: |\r\n      ---\r\n      before---after\r\n---\r\n# body";
        let parsed = parse_handoff_document(content);
        let handoff = parsed.unwrap();
        assert_eq!(
            handoff.completed_tasks[0].description,
            "---\nbefore---after\n"
        );
    }
}
