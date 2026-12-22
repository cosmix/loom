use crate::fs::stage_store::load_stage;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::Stage;
use crate::parser::frontmatter::parse_from_markdown;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
const MAX_SESSION_FILE_BYTES: usize = 1024 * 1024;

/// Check attempt ownership while holding the stage mutation lock.
pub(crate) fn matches_attempt(stage: &Stage, session_id: &str) -> bool {
    !session_id.is_empty() && stage.session.as_deref() == Some(session_id)
}

/// True when `session_id` is the stage's session or its contract writer's session.
/// `matches_attempt` stays the test for the implementation session alone. This
/// one knows an id only: a caller holding the record uses [`matches_owner`].
pub(crate) fn matches_any_attempt(stage: &Stage, session_id: &str) -> bool {
    !session_id.is_empty()
        && (stage.session.as_deref() == Some(session_id)
            || stage.unit_record.contract_session.as_deref() == Some(session_id))
}

/// Whether `stage` names `session` as one of its agents, by the record's kind.
/// It tests neither the session's status nor its stage id.
///
/// The stage invariant is that `session` is a Stage session (a Knowledge
/// session in a knowledge stage) and `unit_record.contract_session` a Contract
/// session, so no other kind owns through `contract_session`. A Contract record
/// is accepted through either pointer, so a record that names only a writer,
/// in `session`, keeps its owner.
pub(crate) fn matches_owner(stage: &Stage, session: &Session) -> bool {
    if session.session_type == SessionType::Contract {
        matches_any_attempt(stage, &session.id)
    } else {
        matches_attempt(stage, &session.id)
    }
}

/// The id to look for the contract writer of `stage` under: `contract_session`,
/// else `session`. The caller reads that record and tests its kind.
pub(crate) fn writer_candidate(stage: &Stage) -> Option<&str> {
    stage
        .unit_record
        .contract_session
        .as_deref()
        .or(stage.session.as_deref())
}

pub(crate) fn session_owns_stage_as(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    allowed: &[SessionType],
) -> Result<()> {
    // Both ids arrive unvalidated from the wire and both are turned into
    // paths below, so traversal shapes have to die before any file is touched.
    crate::validation::validate_id(stage_id).context("invalid stage id")?;
    crate::validation::validate_id(session_id).context("invalid session id")?;

    let stage = load_stage(stage_id, work_dir)?;
    // The id cannot tell which pointer its kind may use: `owns_stage_as`
    // decides that once the record is read.
    if !matches_any_attempt(&stage, session_id) {
        bail!("session '{session_id}' is not active for stage '{stage_id}'");
    }

    let relative = PathBuf::from("sessions").join(format!("{session_id}.md"));
    let content =
        crate::fs::safe_read::read_to_string_bounded(work_dir, &relative, MAX_SESSION_FILE_BYTES)
            .with_context(|| format!("failed to read active session '{session_id}'"))?;
    let session: Session =
        parse_from_markdown(&content, "session").context("invalid active session file")?;
    if !owns_stage_as(&stage, &session, stage_id, session_id, allowed) {
        bail!("request does not match the active running stage session");
    }
    Ok(())
}

/// The ownership test on records already read: the stage names the session as
/// its kind allows ([`matches_owner`]), and the session's record is that
/// session, of an allowed type, running for that stage. A caller that reads the records itself keeps a read failure
/// apart from a mismatch, which `session_owns_stage_as` reports as one error.
pub(crate) fn owns_stage_as(
    stage: &Stage,
    session: &Session,
    stage_id: &str,
    session_id: &str,
    allowed: &[SessionType],
) -> bool {
    matches_owner(stage, session)
        && session.id == session_id
        && session.stage_id.as_deref() == Some(stage_id)
        && allowed.contains(&session.session_type)
        && session.status == SessionStatus::Running
}

#[cfg(test)]
#[path = "ownership_tests.rs"]
mod tests;
