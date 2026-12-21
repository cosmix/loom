//! The commands a refused `loom stage dispute-contract` filing prints for the
//! session to run next.
//!
//! The daemon admits a replacement dispute only when the stage's one trial
//! receipt covers exactly the filed replacement set, so every printed filing
//! follows the `loom check --contracts` trial of the same `--replacement`
//! values.
use super::dispute_kinds::parse_replacement;
use crate::fs::stage_store::load_stage;
use crate::verify::contracts::store::{contract_files, load_freeze};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// What a printed filing repeats of the one that was refused.
pub(super) struct Filed<'a> {
    pub stage_id: &'a str,
    pub reason: &'a str,
    pub evidence_commit: Option<&'a String>,
}

/// `loom stage dispute-contract` for `contract_ids` and `replacements`, quoted
/// for a POSIX shell.
pub(super) fn dispute_contract_command(
    filed: &Filed<'_>,
    contract_ids: &[String],
    replacements: &[String],
) -> String {
    let mut args = vec!["stage", "dispute-contract", filed.stage_id];
    for id in contract_ids {
        args.extend(["--contract", id]);
    }
    for value in replacements {
        args.extend(["--replacement", value]);
    }
    args.extend(["--reason", filed.reason]);
    if let Some(commit) = filed.evidence_commit {
        args.extend(["--evidence-commit", commit]);
    }
    format!("loom {}", shell_words::join(args))
}

/// The trial of `replacements`, then the filing of the same set.
fn trial_and_file(filed: &Filed<'_>, contract_ids: &[String], replacements: &[String]) -> String {
    let mut trial = vec!["check", filed.stage_id, "--contracts"];
    for value in replacements {
        trial.extend(["--replacement", value]);
    }
    format!(
        "loom {} && {}",
        shell_words::join(trial),
        dispute_contract_command(filed, contract_ids, replacements)
    )
}

/// One trial-and-filing command per replaced file, each naming the contracts
/// that file holds (`contract_ids` when it holds none, as a harness file does).
pub(super) fn split_commands(
    work_dir: &Path,
    filed: &Filed<'_>,
    contract_ids: &[String],
    raw: &[String],
) -> Result<Vec<String>> {
    let record = load_freeze(work_dir, filed.stage_id)?;
    let stage = load_stage(filed.stage_id, work_dir)?;
    let held_by = contract_files(record.as_ref(), &stage.contracts);
    raw.iter()
        .map(|value| {
            let (file, _) = parse_replacement(value)?;
            let held: Vec<String> = held_by
                .iter()
                .filter(|(_, path)| **path == file)
                .map(|(id, _)| id.clone())
                .collect();
            let ids = if held.is_empty() { contract_ids } else { &held };
            Ok(trial_and_file(filed, ids, std::slice::from_ref(value)))
        })
        .collect()
}

/// The command that copies each in-worktree replacement of `files` into
/// `scratch`, trials the copies and files them. `in_worktree` holds the index
/// into `raw` and `files` of every replacement the worktree contains; a copy
/// is named after its index, so equal basenames stay apart.
pub(super) fn copy_out_command(
    filed: &Filed<'_>,
    contract_ids: &[String],
    raw: &[String],
    files: &[(String, PathBuf)],
    in_worktree: &[usize],
    scratch: &Path,
) -> Option<String> {
    let mut values = raw.to_vec();
    let mut copies = Vec::with_capacity(in_worktree.len());
    for &index in in_worktree {
        let (file, path) = &files[index];
        let copy = scratch.join(format!("{index}-{}", path.file_name()?.to_string_lossy()));
        copies.push(shell_words::join([
            "cp",
            &path.to_string_lossy(),
            &copy.to_string_lossy(),
        ]));
        values[index] = format!("{file}={}", copy.display());
    }
    copies.push(trial_and_file(filed, contract_ids, &values));
    Some(copies.join(" && "))
}
