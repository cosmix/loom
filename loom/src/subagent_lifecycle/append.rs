//! Appends to a stage's lifecycle journal under its [`JournalLock`].

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Result};

use super::lock::JournalLock;
use super::model::LifecycleRecord;
use super::store::{is_not_found, read_journal, AppendOutcome};
use super::validation::validate_safe_id;

pub(crate) fn append_locked(work_dir: &Path, record: &LifecycleRecord) -> Result<AppendOutcome> {
    let stage_id = record.identity.stage_id();
    validate_safe_id(stage_id)?;
    let rel_dir = PathBuf::from("subagents").join(stage_id);
    crate::fs::safe_fs::safe_create_dir_all(work_dir, &rel_dir, 0o700)?;
    let relpath = rel_dir.join("lifecycle.jsonl");
    let journal = work_dir.join(&relpath);
    let _lock = JournalLock::acquire(&journal)?;
    let existing = match read_journal(&journal) {
        Ok(records) => records,
        Err(error) if is_not_found(&error) => Vec::new(),
        Err(error) => return Err(error),
    };
    ensure!(
        !journal_lacks_final_newline(&journal)?,
        "refusing to append after a torn lifecycle line"
    );
    let outcome = duplicate_outcome(&existing, record);
    if outcome != AppendOutcome::Duplicate {
        let mut line = serde_json::to_vec(record)?;
        line.push(b'\n');
        crate::fs::safe_fs::safe_append(work_dir, &relpath, &line)?;
    }
    Ok(outcome)
}

fn journal_lacks_final_newline(path: &Path) -> Result<bool> {
    let mut file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let len = file.metadata()?.len();
    if len == 0 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut byte = [0_u8; 1];
    file.read_exact(&mut byte)?;
    Ok(byte[0] != b'\n')
}

fn duplicate_outcome(existing: &[LifecycleRecord], incoming: &LifecycleRecord) -> AppendOutcome {
    let mut matching = existing
        .iter()
        .filter(|record| record.event_id == incoming.event_id);
    let Some(first) = matching.next() else {
        return AppendOutcome::Appended;
    };
    if first == incoming && matching.all(|record| record == incoming) {
        AppendOutcome::Duplicate
    } else {
        AppendOutcome::Conflict
    }
}
