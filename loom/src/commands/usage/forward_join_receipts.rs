//! Reads forward and native receipt records from disk.

use std::fs;
use std::path::{Path, PathBuf};

use super::{ProviderDiagnostics, ReceiptThread};
use crate::agent_state::is_safe_id;
use crate::models::forward_receipt::{load_receipts, receipts_path, ForwardReceipt};

const MAX_STAGE_RECEIPT_FILES: usize = 4_096;

pub(super) fn load_root(
    root: Option<&Path>,
    diagnostics: &mut ProviderDiagnostics,
) -> Vec<ForwardReceipt> {
    let Some(root) = root else {
        diagnostics.forward_receipt_scope_unavailable += 1;
        return Vec::new();
    };
    let Some(files) = receipt_files(root, diagnostics) else {
        return Vec::new();
    };
    let mut receipts = Vec::new();
    for (stage_id, path) in files {
        diagnostics.forward_receipt_files_seen += 1;
        let loaded = match load_receipts(&path) {
            Ok(loaded) => loaded,
            Err(_) => {
                diagnostics.unreadable_files += 1;
                continue;
            }
        };
        diagnostics.malformed_forward_receipts += loaded.malformed;
        if loaded.truncated {
            diagnostics.truncated_forward_receipt_files += 1;
            continue;
        }
        for receipt in loaded.receipts {
            if receipt.identity.stage_id == stage_id {
                receipts.push(receipt);
            } else {
                diagnostics.malformed_forward_receipts += 1;
            }
        }
    }
    receipts
}

fn receipt_subagent_entries(
    root: &Path,
    diagnostics: &mut ProviderDiagnostics,
) -> Result<Option<fs::ReadDir>, ()> {
    let subagents = root.join("subagents");
    match subagents.symlink_metadata().and_then(|metadata| {
        if metadata.file_type().is_dir() {
            fs::read_dir(&subagents)
        } else {
            Err(std::io::Error::other("subagents is not a directory"))
        }
    }) {
        Ok(entries) => Ok(Some(entries)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => {
            diagnostics.unreadable_files += 1;
            Err(())
        }
    }
}

fn receipt_files(
    root: &Path,
    diagnostics: &mut ProviderDiagnostics,
) -> Option<Vec<(String, PathBuf)>> {
    if !root.is_dir() {
        diagnostics.missing_forward_receipt_roots += 1;
        return None;
    }
    let entries = match receipt_subagent_entries(root, diagnostics) {
        Ok(Some(entries)) => entries,
        Ok(None) => return Some(Vec::new()),
        Err(()) => return None,
    };
    let mut files = Vec::new();
    for (index, entry) in entries.enumerate() {
        if index >= MAX_STAGE_RECEIPT_FILES {
            diagnostics.truncated_forward_receipt_files += 1;
            return None;
        }
        let Ok(entry) = entry else {
            diagnostics.unreadable_files += 1;
            continue;
        };
        let Some(stage_id) = entry.file_name().to_str().map(str::to_owned) else {
            diagnostics.malformed_forward_receipts += 1;
            continue;
        };
        if !is_safe_id(&stage_id) || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let path = receipts_path(root, &stage_id).ok()?;
        if path
            .symlink_metadata()
            .is_ok_and(|metadata| metadata.is_file())
        {
            files.push((stage_id, path));
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Some(files)
}

/// Threads of every native worker record. An unreadable record cannot name its thread, so it
/// counts as an unreadable file: the thread set is then incomplete and `scope_available` is false.
pub(super) fn native_threads(
    root: &Path,
    diagnostics: &mut ProviderDiagnostics,
) -> Vec<ReceiptThread> {
    let mut rows = Vec::new();
    for stage_id in crate::native_worker::index::stages(root) {
        diagnostics.unreadable_files += crate::native_worker::index::stage_units(root, &stage_id)
            .iter()
            .filter(|unit| unit.is_err())
            .count();
        for thread in crate::native_worker::index::stage_threads(root, &stage_id) {
            rows.push(ReceiptThread {
                thread_id: Some(thread.thread_id),
                observed_at: thread.started_at,
                stage_id: stage_id.clone(),
            });
        }
    }
    rows
}
