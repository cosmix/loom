//! Input validation and sanitization module for loom CLI.
//!
//! This module provides functions to validate user-supplied IDs and other inputs
//! before they are used in file path construction, preventing path traversal attacks
//! and other security issues.

use anyhow::{bail, Result};

/// Maximum allowed length for IDs (runner, track, signal).
pub const MAX_ID_LENGTH: usize = 128;

/// Maximum allowed length for descriptions.
pub const MAX_DESCRIPTION_LENGTH: usize = 500;

/// Maximum allowed length for knowledge content.
pub const MAX_KNOWLEDGE_CONTENT_LENGTH: usize = 50_000;

/// Reserved names that cannot be used as IDs (case-insensitive).
const RESERVED_NAMES: &[&str] = &[
    ".", "..", "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7",
    "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// [`validate_id`] as a predicate for stage path components.
/// IDs are nonempty and at most 128 bytes, with only ASCII alphanumerics, `-` and `_`.
/// Reserved names and `NN-` prefixes are forbidden, as are `.`, `/`, `\`, and `..`.
pub fn valid_stage_path_component(id: &str) -> bool {
    validate_id(id).is_ok()
}

/// Validates that an ID is safe for use in file paths.
///
/// An ID is valid if:
/// - It is not empty
/// - It is no longer than MAX_ID_LENGTH characters
/// - It contains only alphanumeric characters, dashes, and underscores
/// - It does not use reserved system names
///
/// # Arguments
///
/// * `id` - The ID string to validate
///
/// # Returns
///
/// * `Ok(())` if the ID is valid
/// * `Err` with a descriptive message if validation fails
///
/// # Examples
///
/// ```
/// use loom::validation::validate_id;
///
/// assert!(validate_id("runner-001").is_ok());
/// assert!(validate_id("track_2024").is_ok());
/// assert!(validate_id("").is_err());
/// assert!(validate_id("../etc/passwd").is_err());
/// ```
pub fn validate_id(id: &str) -> Result<()> {
    if id.is_empty() {
        bail!("ID cannot be empty");
    }

    if id.len() > MAX_ID_LENGTH {
        bail!(
            "ID too long: {} characters (max {})",
            id.len(),
            MAX_ID_LENGTH
        );
    }

    let valid_chars = id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid_chars {
        bail!("ID '{id}' contains invalid characters. Use only alphanumeric characters, dashes (-), and underscores (_)");
    }

    let id_lower = id.to_lowercase();
    if RESERVED_NAMES.contains(&id_lower.as_str()) {
        bail!("ID '{id}' uses a reserved name");
    }

    // Disallow IDs that look like stage-file depth prefixes (e.g. "01-foo").
    // `find_stage_file` strips a two-digit prefix to recover the stage ID, so a
    // stage whose ID literally starts with two digits and a dash is
    // indistinguishable from the prefixed filename of a stage called "foo".
    // This prevents ambiguous matches that depend on directory iteration order.
    let bytes = id.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b'-'
    {
        bail!(
            "ID '{id}' starts with a two-digit depth prefix (NN-). \
             Such IDs are ambiguous with stage filenames. \
             Use a non-numeric start character."
        );
    }

    Ok(())
}

/// A stage ID passes [`validate_id`] and starts with an ASCII letter or digit.
pub fn validate_stage_id(id: &str) -> Result<()> {
    validate_id(id)?;
    if !id.as_bytes()[0].is_ascii_alphanumeric() {
        bail!("stage ID '{id}' must start with a letter or digit");
    }
    Ok(())
}

/// Returns true if `text` contains only `0-9` and `a-f` and its length is one of `lengths`.
pub fn lower_hex(text: &str, lengths: &[usize]) -> bool {
    lengths.contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Validates that a description is within acceptable length limits.
///
/// # Arguments
///
/// * `description` - The description string to validate
///
/// # Returns
///
/// * `Ok(())` if the description is valid
/// * `Err` with a descriptive message if validation fails
pub fn validate_description(description: &str) -> Result<()> {
    if description.len() > MAX_DESCRIPTION_LENGTH {
        bail!(
            "Description too long: {} characters (max {})",
            description.len(),
            MAX_DESCRIPTION_LENGTH
        );
    }

    Ok(())
}

/// Validates that knowledge content is within acceptable length limits.
///
/// # Arguments
///
/// * `content` - The knowledge content string to validate
///
/// # Returns
///
/// * `Ok(())` if the content is valid
/// * `Err` with a descriptive message if validation fails
pub fn validate_knowledge_content(content: &str) -> Result<()> {
    if content.is_empty() {
        bail!("Knowledge content cannot be empty");
    }

    if content.len() > MAX_KNOWLEDGE_CONTENT_LENGTH {
        bail!(
            "Knowledge content too long: {} bytes (max {})",
            content.len(),
            MAX_KNOWLEDGE_CONTENT_LENGTH
        );
    }

    Ok(())
}

/// Clap value parser for validating ID arguments.
///
/// Use this with clap's `value_parser` attribute to validate IDs at parse time.
///
/// # Examples
///
/// ```ignore
/// #[arg(value_parser = clap_id_validator)]
/// id: String,
/// ```
pub fn clap_id_validator(s: &str) -> Result<String, String> {
    validate_id(s).map_err(|e| e.to_string())?;
    Ok(s.to_string())
}

/// Clap value parser for validating description arguments.
pub fn clap_description_validator(s: &str) -> Result<String, String> {
    validate_description(s).map_err(|e| e.to_string())?;
    Ok(s.to_string())
}

/// Clap value parser for validating knowledge content arguments.
pub fn clap_knowledge_content_validator(s: &str) -> Result<String, String> {
    validate_knowledge_content(s).map_err(|e| e.to_string())?;
    Ok(s.to_string())
}

#[cfg(test)]
mod ids_contract_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_stage_id_requires_a_letter_or_digit_first() {
        for id in ["-x", "_x", "-", "_"] {
            let message = validate_stage_id(id).unwrap_err().to_string();
            assert!(
                message.contains("must start with a letter or digit"),
                "{message}"
            );
        }
        for id in ["x-1", "9a", "a_"] {
            assert!(validate_stage_id(id).is_ok(), "{id:?}");
        }
        assert!(validate_id("_x").is_ok());
        assert!(validate_id("-x").is_ok());
        assert!(clap_id_validator("_fixture").is_ok());
    }

    #[test]
    fn valid_stage_path_component_follows_validate_id() {
        for id in ["stage-1", "a_b"] {
            assert!(valid_stage_path_component(id), "{id:?}");
        }
        for id in ["stage-1.a_b", ".hidden", "01-foo", "con", "", "a/b", ".."] {
            assert!(!valid_stage_path_component(id), "{id:?}");
        }
    }

    #[test]
    fn test_validate_id_valid() {
        assert!(validate_id("runner-001").is_ok());
        assert!(validate_id("track_2024").is_ok());
        assert!(validate_id("se-001").is_ok());
        assert!(validate_id("MyRunner123").is_ok());
        assert!(validate_id("a").is_ok());
    }

    #[test]
    fn test_validate_id_empty() {
        let result = validate_id("");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("cannot be empty"));
    }

    #[test]
    fn test_validate_id_too_long() {
        let long_id = "a".repeat(MAX_ID_LENGTH + 1);
        let result = validate_id(&long_id);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("too long"));
    }

    #[test]
    fn test_validate_id_invalid_chars() {
        assert!(validate_id("runner/001").is_err());
        assert!(validate_id("../passwd").is_err());
        assert!(validate_id("runner 001").is_err());
        assert!(validate_id("runner.md").is_err());
        assert!(validate_id("runner:001").is_err());
    }

    #[test]
    fn test_validate_id_reserved_names() {
        assert!(validate_id(".").is_err());
        assert!(validate_id("..").is_err());
        assert!(validate_id("CON").is_err());
        assert!(validate_id("nul").is_err());
        assert!(validate_id("AUX").is_err());
    }

    #[test]
    fn test_validate_id_depth_prefix_forbidden() {
        // Stage IDs that look like depth-prefixed filenames must be rejected (C-23)
        assert!(validate_id("01-foo").is_err());
        assert!(validate_id("12-some-stage").is_err());
        assert!(validate_id("99-last").is_err());
        // Valid: no two-digit-dash prefix
        assert!(validate_id("1-foo").is_ok()); // only one leading digit — not a prefix
        assert!(validate_id("foo-01").is_ok()); // digits not at start
        assert!(validate_id("stage-01-core").is_ok());
    }

    #[test]
    fn test_validate_description_valid() {
        assert!(validate_description("A short description").is_ok());
        assert!(validate_description("").is_ok()); // Empty description is allowed
    }

    #[test]
    fn test_validate_description_too_long() {
        let long_desc = "a".repeat(MAX_DESCRIPTION_LENGTH + 1);
        assert!(validate_description(&long_desc).is_err());
    }

    #[test]
    fn test_clap_validators() {
        assert!(clap_id_validator("valid-id").is_ok());
        assert!(clap_id_validator("../invalid").is_err());

        assert!(clap_description_validator("Valid description").is_ok());
    }

    #[test]
    fn test_validate_knowledge_content_valid() {
        assert!(validate_knowledge_content("Some knowledge content").is_ok());
        assert!(validate_knowledge_content(
            "A longer piece of knowledge with multiple lines\nand more details"
        )
        .is_ok());

        let long_content = "a".repeat(MAX_KNOWLEDGE_CONTENT_LENGTH);
        assert!(validate_knowledge_content(&long_content).is_ok());
    }

    #[test]
    fn test_validate_knowledge_content_empty() {
        let result = validate_knowledge_content("");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("cannot be empty"));
    }

    #[test]
    fn test_validate_knowledge_content_too_long() {
        let too_long = "a".repeat(MAX_KNOWLEDGE_CONTENT_LENGTH + 1);
        let result = validate_knowledge_content(&too_long);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("too long"));
    }

    #[test]
    fn test_clap_knowledge_content_validator() {
        assert!(clap_knowledge_content_validator("Valid knowledge content").is_ok());
        assert!(clap_knowledge_content_validator("").is_err());

        let too_long = "a".repeat(MAX_KNOWLEDGE_CONTENT_LENGTH + 1);
        assert!(clap_knowledge_content_validator(&too_long).is_err());
    }
}
