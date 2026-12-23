//! Reads the transcript evidence a lifecycle record names, and decides whether a
//! stopped worker's transcript still ends the task its stop recorded.

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use serde_json::Value;

use super::claude::{ClaudeEvidenceError, TranscriptEvidence};
use super::claude_event::{digest, malformed};
use crate::agent_state::progress::entry_type;
use crate::agent_state::HandbackFold;

const MAX_FINAL_RECORD_BYTES: u64 = 1024 * 1024;
/// Most bytes a transcript may have grown since the stop. Claude Code writes
/// about 2 KB after the hook returns.
const MAX_LATER_BYTES: u64 = 1024 * 1024;

pub(super) fn transcript_evidence(path: &Path) -> Result<TranscriptEvidence, ClaudeEvidenceError> {
    let read = read_stable_from(path, |len| Ok(len.saturating_sub(MAX_FINAL_RECORD_BYTES)))?;
    let line = final_record_line(&read.bytes, read.start)?;
    parse_object(line)?;
    Ok(TranscriptEvidence {
        transcript_bytes: read.start + read.bytes.len() as u64,
        final_record_sha256: digest(line),
    })
}

/// Fail unless the transcript still holds the record `stop` names at the byte
/// it names, and every row written since only closes the task that ended
/// there: the result of the handback call, or bookkeeping. Claude Code writes
/// those rows after the SubagentStop hook returns. A row that puts the worker
/// back to work (a tool call, a prompt, a notification) makes the stop stale.
pub(super) fn verify_ended_since(
    path: &Path,
    stop: &TranscriptEvidence,
) -> Result<(), ClaudeEvidenceError> {
    let changed = || ClaudeEvidenceError::Stale("transcript changed after stop".into());
    let read = read_stable_from(path, |len| {
        let later = len.checked_sub(stop.transcript_bytes);
        if later.is_none_or(|bytes| bytes > MAX_LATER_BYTES) {
            return Err(changed());
        }
        Ok(stop.transcript_bytes.saturating_sub(MAX_FINAL_RECORD_BYTES))
    })?;
    let at_stop = usize::try_from(stop.transcript_bytes - read.start).map_err(malformed)?;
    let (recorded, later) = read.bytes.split_at(at_stop);
    if recorded.last() != Some(&b'\n') {
        return Err(changed());
    }
    let line = final_record_line(recorded, read.start)?;
    if digest(line) != stop.final_record_sha256 {
        return Err(changed());
    }
    if later.is_empty() || only_closes_task(line, later)? {
        return Ok(());
    }
    Err(ClaudeEvidenceError::Stale(
        "the worker resumed after its stop".into(),
    ))
}

/// Whether the rows of `later` leave the task that `final_record` ended closed.
fn only_closes_task(final_record: &[u8], later: &[u8]) -> Result<bool, ClaudeEvidenceError> {
    let mut fold = HandbackFold::default();
    fold.observe(&parse_object(final_record)?);
    let handed_back = fold.handed_back();
    for line in later.split(|byte| *byte == b'\n').filter(|l| !l.is_empty()) {
        let Ok(row) = parse_object(line) else {
            return Ok(false);
        };
        // Without a handback to close, any turn or untyped row is new work.
        if !handed_back && matches!(entry_type(&row), None | Some("user" | "assistant")) {
            return Ok(false);
        }
        fold.observe(&row);
    }
    Ok(!handed_back || fold.handed_back())
}

fn parse_object(line: &[u8]) -> Result<Value, ClaudeEvidenceError> {
    let record = serde_json::from_slice::<Value>(line).map_err(malformed)?;
    if !record.is_object() {
        return Err(ClaudeEvidenceError::Malformed(
            "transcript record is not an object".into(),
        ));
    }
    Ok(record)
}

/// The bytes of a transcript from `start` to its newline-terminated end.
struct StableRead {
    start: u64,
    bytes: Vec<u8>,
}

/// Read `path` from the offset `start_for` picks for its length to its end,
/// refusing a file that grows or is replaced during the read, or is torn.
fn read_stable_from(
    path: &Path,
    start_for: impl FnOnce(u64) -> Result<u64, ClaudeEvidenceError>,
) -> Result<StableRead, ClaudeEvidenceError> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    let before = file.metadata()?.len();
    if before == 0 {
        return Err(ClaudeEvidenceError::Malformed("empty transcript".into()));
    }
    let start = start_for(before)?;
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity(usize::try_from(before - start).map_err(malformed)?);
    file.by_ref().take(before - start).read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    let leaf = fs::symlink_metadata(path)?;
    if after.len() != before
        || after.dev() != leaf.dev()
        || after.ino() != leaf.ino()
        || bytes.len() as u64 != before - start
        || bytes.last() != Some(&b'\n')
    {
        return Err(ClaudeEvidenceError::Stale(
            "transcript is growing or torn".into(),
        ));
    }
    Ok(StableRead { start, bytes })
}

/// The last record of `bytes`, which end with its newline and begin at byte
/// `start` of the transcript.
fn final_record_line(bytes: &[u8], start: u64) -> Result<&[u8], ClaudeEvidenceError> {
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let previous = body.iter().rposition(|byte| *byte == b'\n');
    let line = &body[previous.map_or(0, |index| index + 1)..];
    if line.is_empty() || (start > 0 && previous.is_none()) {
        return Err(ClaudeEvidenceError::Malformed(
            "final transcript record exceeds cap".into(),
        ));
    }
    Ok(line)
}
