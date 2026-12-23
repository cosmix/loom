//! Heartbeat file storage helpers.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::heartbeat::{Heartbeat, JUDGE_STEM_SUFFIX};

/// Read a heartbeat file.
pub fn read_heartbeat(path: &Path) -> Result<Heartbeat> {
    let root = path
        .parent()
        .and_then(Path::parent)
        .context("Invalid heartbeat path")?;
    let relative = path.strip_prefix(root)?;
    let root = root
        .canonicalize()
        .context("Failed to resolve heartbeat workspace")?;
    let content = crate::fs::safe_read::read_to_string_bounded(&root, relative, 64 * 1024)
        .with_context(|| format!("Failed to read heartbeat file: {}", path.display()))?;
    serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse heartbeat file: {}", path.display()))
}

/// Write a heartbeat file.
pub fn write_heartbeat(work_dir: &Path, heartbeat: &Heartbeat) -> Result<PathBuf> {
    let heartbeat_dir = work_dir.join("heartbeat");
    if !heartbeat_dir.exists() {
        std::fs::create_dir_all(&heartbeat_dir).with_context(|| {
            format!(
                "Failed to create heartbeat directory: {}",
                heartbeat_dir.display()
            )
        })?;
    }

    let path = heartbeat_dir.join(format!("{}.json", heartbeat.stage_id));
    let content =
        serde_json::to_string_pretty(heartbeat).context("Failed to serialize heartbeat")?;
    std::fs::write(&path, content)
        .with_context(|| format!("Failed to write heartbeat file: {}", path.display()))?;
    Ok(path)
}

/// Remove a heartbeat file.
pub fn remove_heartbeat(work_dir: &Path, stage_id: &str) -> Result<()> {
    let path = heartbeat_path(work_dir, stage_id);
    if path.exists() {
        std::fs::remove_file(&path)
            .with_context(|| format!("Failed to remove heartbeat file: {}", path.display()))?;
    }
    Ok(())
}

/// Get the heartbeat path for a stage.
pub fn heartbeat_path(work_dir: &Path, stage_id: &str) -> PathBuf {
    work_dir.join("heartbeat").join(format!("{stage_id}.json"))
}

/// Get the distinct adjudication-heartbeat path for a stage.
pub fn judge_heartbeat_path(work_dir: &Path, stage_id: &str) -> PathBuf {
    work_dir
        .join("heartbeat")
        .join(format!("{stage_id}{JUDGE_STEM_SUFFIX}.json"))
}

/// File-stem suffix marking a heartbeat as a contract writer's rather than a
/// stage session's: `<stage-id>.contract.json`.
pub const CONTRACT_STEM_SUFFIX: &str = ".contract";

/// Get the distinct contract-writer heartbeat path for a stage.
pub fn contract_heartbeat_path(work_dir: &Path, stage_id: &str) -> PathBuf {
    work_dir
        .join("heartbeat")
        .join(format!("{stage_id}{CONTRACT_STEM_SUFFIX}.json"))
}

/// File-stem suffix marking a heartbeat as a merge resolver's:
/// `<stage-id>.merge.json`. The stage record still names the worker whose merge
/// conflicted, so the resolver writes a file of its own on the same stage key.
pub const MERGE_STEM_SUFFIX: &str = ".merge";

/// Get the distinct merge-resolver heartbeat path for a stage.
pub fn merge_heartbeat_path(work_dir: &Path, stage_id: &str) -> PathBuf {
    work_dir
        .join("heartbeat")
        .join(format!("{stage_id}{MERGE_STEM_SUFFIX}.json"))
}

/// Remove a stage's judge heartbeat file if it exists.
pub fn cleanup_judge_heartbeat(work_dir: &Path, stage_id: &str) {
    let path = judge_heartbeat_path(work_dir, stage_id);
    if let Err(error) = std::fs::remove_file(&path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(
                target: "loom::adjudication",
                stage = %stage_id,
                path = %path.display(),
                %error,
                "failed to remove the judge heartbeat",
            );
        }
    }
}

/// Remove a stage's contract writer heartbeat file if it exists.
pub fn cleanup_contract_heartbeat(work_dir: &Path, stage_id: &str) {
    let path = contract_heartbeat_path(work_dir, stage_id);
    if let Err(error) = std::fs::remove_file(&path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(
                target: "loom::contract",
                stage = %stage_id,
                path = %path.display(),
                %error,
                "failed to remove the contract writer heartbeat",
            );
        }
    }
}

/// Remove the contract writer heartbeat only when `session_id` wrote it.
pub fn cleanup_contract_heartbeat_of(work_dir: &Path, stage_id: &str, session_id: &str) {
    let owned = read_heartbeat(&contract_heartbeat_path(work_dir, stage_id))
        .is_ok_and(|heartbeat| heartbeat.session_id == session_id);
    if owned {
        cleanup_contract_heartbeat(work_dir, stage_id);
    }
}

/// Remove the merge resolver heartbeat only when `session_id` wrote it.
pub fn cleanup_merge_heartbeat_of(work_dir: &Path, stage_id: &str, session_id: &str) {
    let path = merge_heartbeat_path(work_dir, stage_id);
    if !read_heartbeat(&path).is_ok_and(|heartbeat| heartbeat.session_id == session_id) {
        return;
    }
    if let Err(error) = std::fs::remove_file(&path) {
        tracing::warn!(
            stage = %stage_id,
            path = %path.display(),
            %error,
            "failed to remove the merge resolver heartbeat",
        );
    }
}

/// Read the latest resident-token measurement for a stage.
pub fn stage_context_tokens(work_dir: &Path, stage_id: &str) -> Option<u32> {
    read_heartbeat(&heartbeat_path(work_dir, stage_id))
        .ok()
        .and_then(|heartbeat| heartbeat.context_tokens)
}
