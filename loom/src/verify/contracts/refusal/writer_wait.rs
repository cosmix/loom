//! `contracts/<stage>/writer-waiting` names the contract writer with an open question.

use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result};

use crate::fs::session_files::load_session_exact;
use crate::models::session::SessionType;

use super::{
    atomic_write_locked, canonical_work_dir, locked_dir_update, read_bounded, refusal_dir, Stage,
    CONTRACTS_DIR,
};

const MARKER: &str = "writer-waiting";
const MAX_MARKER_BYTES: usize = 1024;

/// Record a wait if the calling session is the stage's contract writer.
/// `true` means the caller is a contract session, so the stage record is not
/// its to change; a retired one leaves the marker alone too.
pub fn begin(work_dir: &Path, stage: &Stage, session_id: Option<&str>) -> Result<bool> {
    let Some(writer) =
        session_id.filter(|id| stage.unit_record.contract_session.as_deref() == Some(*id))
    else {
        return is_retired_writer(work_dir, session_id);
    };
    let dir = refusal_dir(work_dir, &stage.id)?;
    locked_dir_update(&dir, || atomic_write_locked(&dir.join(MARKER), writer))
        .context("failed to record the contract writer's wait")?;
    Ok(true)
}

/// Clear the wait if the calling session is the stage's contract writer.
/// Returns `true` for a contract session, as [`begin`] does.
pub fn end(work_dir: &Path, stage: &Stage, session_id: Option<&str>) -> Result<bool> {
    if session_id.is_none() || session_id != stage.unit_record.contract_session.as_deref() {
        return is_retired_writer(work_dir, session_id);
    }
    let dir = refusal_dir(work_dir, &stage.id)?;
    locked_dir_update(&dir, || match std::fs::remove_file(dir.join(MARKER)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    })
    .context("failed to clear the contract writer's wait")?;
    Ok(true)
}

/// Whether a caller the stage does not name as its writer is a contract
/// session all the same: a retired one that still runs. It is never the stage
/// session.
fn is_retired_writer(work_dir: &Path, session_id: Option<&str>) -> Result<bool> {
    let Some(session_id) = session_id else {
        return Ok(false);
    };
    Ok(load_session_exact(work_dir, session_id)?
        .is_some_and(|session| session.session_type == SessionType::Contract))
}

/// Whether the marker names this writer.
pub fn waits(work_dir: &Path, stage_id: &str, session_id: &str) -> bool {
    let Ok(root) = canonical_work_dir(work_dir, stage_id) else {
        return false;
    };
    let relative = Path::new(CONTRACTS_DIR).join(stage_id).join(MARKER);
    read_bounded(&root, &relative, MAX_MARKER_BYTES)
        .is_ok_and(|bytes| bytes == session_id.as_bytes())
}
