//! Session file lookup utilities with prefix matching support
//!
//! Session files are stored in `.loom/work/sessions/` with the naming pattern `{session_id}.md`.
//! This module provides utilities for finding session files by exact ID or prefix match,
//! as well as querying sessions by stage assignment.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use crate::fs::locking::locked_write;
use crate::models::session::Session;
use crate::parser::markdown::parse_frontmatter_strings;

mod enumerate;
#[path = "session_files/exact.rs"]
mod exact;
#[path = "session_files/fullscreen.rs"]
mod fullscreen;
pub use enumerate::{enumerate_sessions, SessionEnumeration, SessionRecord};
pub(crate) use exact::validate_session_file_id;
pub use exact::{
    load_session_exact, load_session_exact_unlocked, mark_session_terminal_reason,
    record_session_context_exact, record_session_heartbeat_exact,
};
pub use fullscreen::record_session_fullscreen_exact;

/// Persist a session to `.loom/work/sessions/{id}.md`.
///
/// Creates or replaces the full record under the parent-directory lock using
/// atomic replacement. For field mutations, use the exact locked delta APIs
/// to avoid overwriting newer fields with a stale snapshot.
pub fn save_session(session: &Session, work_dir: &Path) -> Result<()> {
    validate_session_file_id(&session.id).context("Invalid session file id")?;
    let sessions_dir = work_dir.join("sessions");
    if !sessions_dir.exists() {
        fs::create_dir_all(&sessions_dir).context("Failed to create sessions directory")?;
    }

    let session_file = sessions_dir.join(format!("{}.md", session.id));
    let content = session_to_markdown(session);

    locked_write(&session_file, &content)
        .with_context(|| format!("Failed to write session file: {}", session_file.display()))?;

    Ok(())
}

/// Serialize a session to its on-disk markdown representation: YAML frontmatter
/// (the authoritative machine-readable form parsed back via
/// [`crate::parser::frontmatter::parse_from_markdown`]) followed by a
/// human-readable body.
pub fn session_to_markdown(session: &Session) -> String {
    let yaml = crate::yaml::to_string(session).unwrap_or_else(|_| String::from("{}"));

    format!(
        "---\n{yaml}---\n\n# Session: {}\n\n## Details\n\n- **Status**: {:?}\n- **Stage**: {}\n- **Context**: {} tokens\n",
        session.id,
        session.status,
        session.stage_id.as_deref().unwrap_or("None"),
        session.context_tokens
    )
}

/// Find a session file by ID or prefix.
///
/// First attempts an exact match: `{id}.md`
/// If not found, scans the sessions directory for files starting with the given prefix.
///
/// # Arguments
/// * `work_dir` - Path to the `.loom/work/` directory
/// * `id` - The session ID or prefix to find
///
/// # Returns
/// * `Ok(Some(path))` - Single match found
/// * `Ok(None)` - No matches found
/// * `Err` - Multiple matches found (ambiguous prefix) or filesystem error
pub fn find_session_file(work_dir: &Path, id: &str) -> Result<Option<PathBuf>> {
    let sessions_dir = work_dir.join("sessions");

    if !sessions_dir.exists() {
        return Ok(None);
    }

    // Try exact match first
    let exact_path = sessions_dir.join(format!("{id}.md"));
    if exact_path.exists() {
        return Ok(Some(exact_path));
    }

    let matches = prefix_matches(&sessions_dir, id)?;
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches.into_iter().next().unwrap())),
        _ => Err(ambiguous_prefix_error(id, &matches)),
    }
}

fn prefix_matches(sessions_dir: &Path, id: &str) -> Result<Vec<PathBuf>> {
    let entries = fs::read_dir(sessions_dir).with_context(|| {
        format!(
            "Failed to read sessions directory: {}",
            sessions_dir.display()
        )
    })?;

    let mut matches: Vec<PathBuf> = Vec::new();

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }

        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if stem.starts_with(id) {
                matches.push(path);
            }
        }
    }

    Ok(matches)
}

fn ambiguous_prefix_error(id: &str, matches: &[PathBuf]) -> anyhow::Error {
    let match_names: Vec<String> = matches
        .iter()
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(String::from))
        .collect();
    anyhow::anyhow!(
        "Ambiguous session prefix '{}': matches {} sessions ({})",
        id,
        matches.len(),
        match_names.join(", ")
    )
}

/// Extract session ID from a session file path.
///
/// # Arguments
/// * `path` - Path to the session file
///
/// # Returns
/// The session ID (filename without extension)
pub fn extract_session_id(path: &Path) -> Option<String> {
    path.file_stem().and_then(|s| s.to_str()).map(String::from)
}

/// Find a single session ID for a stage.
///
/// Scans `.loom/work/sessions/` for a session assigned to the given stage.
/// Returns the first matching session ID found.
///
/// # Arguments
/// * `stage_id` - The stage ID to search for
/// * `work_dir` - Path to the `.loom/work/` directory
///
/// # Returns
/// * `Some(session_id)` - If a session for this stage is found
/// * `None` - If no session is found or sessions directory doesn't exist
///
/// # Example
/// ```no_run
/// use std::path::Path;
/// use loom::fs::session_files::find_session_for_stage;
///
/// let work_dir = Path::new(".loom/work");
/// if let Some(session_id) = find_session_for_stage("my-stage", work_dir) {
///     println!("Found session: {}", session_id);
/// }
/// ```
pub fn find_session_for_stage(stage_id: &str, work_dir: &Path) -> Option<String> {
    let sessions_dir = work_dir.join("sessions");
    if !sessions_dir.exists() {
        return None;
    }

    let entries = fs::read_dir(&sessions_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let path = Path::new(&name);
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }

        if let Ok(content) =
            crate::fs::safe_read::read_to_string_bounded(&sessions_dir, path, 1024 * 1024)
        {
            if let Ok(frontmatter) = parse_frontmatter_strings(&content) {
                if frontmatter.get("stage_id").map(|s| s.as_str()) == Some(stage_id) {
                    if let Some(session_id) = frontmatter.get("id") {
                        return Some(session_id.clone());
                    }
                }
            }
        }
    }
    None
}

/// Find all session IDs associated with a stage.
///
/// Scans `.loom/work/sessions/` and returns IDs of all sessions assigned to the given stage.
/// Useful for cleanup operations where multiple sessions may exist for a stage.
///
/// # Arguments
/// * `stage_id` - The stage ID to search for
/// * `work_dir` - Path to the `.loom/work/` directory
///
/// # Returns
/// * `Ok(Vec<String>)` - List of session IDs (may be empty)
/// * `Err` - Filesystem error reading sessions directory
///
/// # Example
/// ```no_run
/// use std::path::Path;
/// use loom::fs::session_files::find_sessions_for_stage;
///
/// let work_dir = Path::new(".loom/work");
/// let sessions = find_sessions_for_stage("my-stage", work_dir).unwrap();
/// println!("Found {} session(s)", sessions.len());
/// ```
pub fn find_sessions_for_stage(stage_id: &str, work_dir: &Path) -> Result<Vec<String>> {
    let enumeration = enumerate_sessions(work_dir)?;
    for warning in &enumeration.diagnostics {
        tracing::warn!("{warning}");
    }
    Ok(enumeration
        .records
        .into_iter()
        .filter(|record| record.stage_id.as_deref() == Some(stage_id))
        .map(|record| record.id)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_find_session_file_exact_match() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();
        let sessions_dir = work_dir.join("sessions");
        fs::create_dir_all(&sessions_dir).unwrap();

        fs::write(sessions_dir.join("session-abc123.md"), "content").unwrap();

        let result = find_session_file(work_dir, "session-abc123").unwrap();
        assert!(result.is_some());
        assert!(result.unwrap().ends_with("session-abc123.md"));
    }

    #[test]
    fn test_find_session_file_prefix_match() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();
        let sessions_dir = work_dir.join("sessions");
        fs::create_dir_all(&sessions_dir).unwrap();

        fs::write(sessions_dir.join("session-abc123.md"), "content").unwrap();
        fs::write(sessions_dir.join("session-xyz789.md"), "content").unwrap();

        // Prefix "session-abc" should match "session-abc123"
        let result = find_session_file(work_dir, "session-abc").unwrap();
        assert!(result.is_some());
        assert!(result.unwrap().ends_with("session-abc123.md"));
    }

    #[test]
    fn test_find_session_file_ambiguous_prefix() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();
        let sessions_dir = work_dir.join("sessions");
        fs::create_dir_all(&sessions_dir).unwrap();

        fs::write(sessions_dir.join("session-abc123.md"), "content").unwrap();
        fs::write(sessions_dir.join("session-abc456.md"), "content").unwrap();

        // Prefix "session-abc" matches both
        let result = find_session_file(work_dir, "session-abc");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("Ambiguous"));
    }

    #[test]
    fn test_find_session_file_not_found() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();
        let sessions_dir = work_dir.join("sessions");
        fs::create_dir_all(&sessions_dir).unwrap();

        fs::write(sessions_dir.join("session-abc123.md"), "content").unwrap();

        let result = find_session_file(work_dir, "session-xyz").unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_find_session_file_no_sessions_dir() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();

        let result = find_session_file(work_dir, "session-abc").unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_find_session_file_exact_match_preferred() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();
        let sessions_dir = work_dir.join("sessions");
        fs::create_dir_all(&sessions_dir).unwrap();

        // Create files where one is an exact match and another starts with same prefix
        fs::write(sessions_dir.join("session-abc.md"), "exact").unwrap();
        fs::write(sessions_dir.join("session-abc123.md"), "prefix").unwrap();

        // Exact match "session-abc" should be preferred
        let result = find_session_file(work_dir, "session-abc").unwrap();
        assert!(result.is_some());
        assert!(result.unwrap().ends_with("session-abc.md"));
    }

    #[test]
    fn test_find_session_for_stage_skips_an_oversized_session() {
        let work_dir = TempDir::new().unwrap();
        let sessions_dir = work_dir.path().join("sessions");
        fs::create_dir(&sessions_dir).unwrap();
        let path = sessions_dir.join("session-1.md");
        let frontmatter = "---\nid: session-1\nstage_id: test-stage\n---\n";
        fs::write(&path, frontmatter).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(1024 * 1024 + 1)
            .unwrap();

        assert_eq!(find_session_for_stage("test-stage", work_dir.path()), None);
    }

    #[test]
    fn test_extract_session_id() {
        let path = PathBuf::from("/work/sessions/session-abc123.md");
        assert_eq!(
            extract_session_id(&path),
            Some("session-abc123".to_string())
        );
    }
}
