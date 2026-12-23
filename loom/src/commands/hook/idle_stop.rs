//! Stop-hook decision for unattended stage and contract writer sessions.

use std::ffi::OsStr;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use crate::context::hook_target::non_empty_env;
use crate::fs::safe_fs::{flock_exclusive, safe_open_dirfd};
use crate::fs::safe_read::{is_not_found, read_bounded_at};
use crate::fs::safe_replace::publish_in_dir;
use crate::fs::session_files::load_session_exact;
use crate::fs::work_dir::WorkDir;
use crate::host_verify::store::load_current;
use crate::host_verify::submit::quiet::requested_only_by_autorun;
use crate::models::{
    session::SessionType,
    stage::{Stage, StageStatus},
};
use crate::orchestrator::monitor::heartbeat::{
    contract_heartbeat_path, heartbeat_path, read_heartbeat,
};
use crate::orchestrator::Orchestrator;
use crate::plan_session::spool::read_payload;
use crate::subagent_lifecycle::store::ChildDisposition;
use crate::validation::validate_id;

#[path = "idle_stop_dispute.rs"]
mod dispute;
#[path = "idle_stop_writer.rs"]
mod writer;
use writer::{decide_writer, WriterStopFacts};

const MARKER_NAME: &str = ".idle-stop";
const MAX_MARKER_BYTES: usize = 256;

/// How many times one session is told to reach a recorded exit.
pub(crate) const MAX_IDLE_STOP_BLOCKS: u32 = 3;

/// What the hook knows when the main agent of a session stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StopFacts {
    /// The stage is `Executing` and names this session as its current one.
    pub owns_executing_stage: bool,
    /// The session runs the stage's work (a stage or knowledge session), and
    /// is no contract writer, adjudicator or merge resolver.
    pub stage_session: bool,
    /// `Some(true)`: no subagent or worker of this session is active.
    /// `Some(false)`: one is. `None`: the evidence could not be read.
    pub children_quiet: Option<bool>,
    /// A host job (check, completion, freeze) of the stage is not terminal.
    pub host_job_live: bool,
    /// This is the first block, or the session heartbeat timestamp changed.
    pub worked_since_last_block: bool,
    /// Blocks this session has already received from this check.
    pub blocks_so_far: u32,
    /// Background tasks of the session the Stop payload lists as in flight.
    pub background_tasks: u32,
    /// This session was already sent the background-task notice.
    pub background_notice_sent: bool,
}

/// The reason to block the stop with, or `None` to let the session stop.
pub(crate) fn decide(stage_id: &str, facts: &StopFacts) -> Option<String> {
    if !facts.owns_executing_stage
        || !facts.stage_session
        || facts.children_quiet != Some(true)
        || facts.host_job_live
        || !facts.worked_since_last_block
        || facts.blocks_so_far >= MAX_IDLE_STOP_BLOCKS
        || (facts.background_tasks > 0 && facts.background_notice_sent)
    {
        return None;
    }

    Some(match facts.background_tasks {
        0 => idle_reason(stage_id),
        tasks => background_reason(stage_id, tasks),
    })
}

fn idle_reason(stage_id: &str) -> String {
    format!(
        "Stage {stage_id} is still Executing and this session runs unattended: nobody reads a final message. \
         End in a recorded state. (1) Finish: commit, then `loom stage complete {stage_id}`. \
         (2) A wrong check, contract, finding or integrity event: file the dispute that names it; \
         a refused commit does not stop a filing. (3) Something only a person can give \
         (a credential, a host install, a decision, a denied permission): `loom stage block {stage_id} \
         \"<what is needed and why>\"`, or AskUserQuestion when one answer unblocks you. \
         If a background command or agent of yours is still running, wait for it; \
         this notice does not repeat until the session records a new heartbeat."
    )
}

fn background_reason(stage_id: &str, tasks: u32) -> String {
    let (noun, verb) = if tasks == 1 {
        ("task", "is")
    } else {
        ("tasks", "are")
    };
    format!(
        "Stage {stage_id} is still Executing and {tasks} background {noun} of this session {verb} in flight. \
         If you are waiting on them, end your turn again: this notice is not counted and is given once per session. \
         If your work is finished or cannot continue, end in a recorded state, because this session runs \
         unattended and nobody reads a final message. \
         (1) Finish: commit, then `loom stage complete {stage_id}`. \
         (2) A wrong check, contract, finding or integrity event: file the dispute that names it; \
         a refused commit does not stop a filing. \
         (3) Something only a person can give (a credential, a host install, a decision, a denied permission): \
         `loom stage block {stage_id} \"<what is needed and why>\"`, or AskUserQuestion when one answer unblocks you."
    )
}

/// `loom hook idle-stop`: reads the Stop payload on stdin, prints one
/// `{"decision":"block","reason":...}` object or nothing. Always `Ok`.
pub fn emit_idle_stop() -> Result<()> {
    if let Some(line) = idle_stop_line() {
        let _ = writeln!(std::io::stdout().lock(), "{line}");
    }
    Ok(())
}

fn idle_stop_line() -> Option<String> {
    let stage_id = non_empty_env("LOOM_STAGE_ID")?;
    validate_id(&stage_id).ok()?;
    let payload = read_payload(std::io::stdin().lock())?;
    if !matches!(
        payload.as_object()?.get("stop_hook_active"),
        None | Some(Value::Bool(false))
    ) {
        return None;
    }

    let background_tasks = background_task_count(&payload)?;
    let session_id = non_empty_env("LOOM_SESSION_ID")?;
    let scratch_dir = non_empty_env("LOOM_SCRATCH_DIR")?;
    let work_dir = WorkDir::new(non_empty_env("LOOM_WORK_DIR")?).ok()?;
    block_line(
        work_dir.root(),
        &stage_id,
        &session_id,
        Path::new(&scratch_dir),
        background_tasks,
    )
}

/// Background tasks the Stop payload lists as in flight. An absent or `null`
/// field means none; any other non-array value is unreadable evidence.
fn background_task_count(payload: &Value) -> Option<u32> {
    match payload.get("background_tasks") {
        None | Some(Value::Null) => Some(0),
        Some(Value::Array(tasks)) => Some(u32::try_from(tasks.len()).unwrap_or(u32::MAX)),
        Some(_) => None,
    }
}

pub(crate) fn block_line(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    scratch: &Path,
    background_tasks: u32,
) -> Option<String> {
    let stage = crate::fs::stage_store::load_stage(stage_id, work_dir).ok()?;
    if stage.id != stage_id {
        return None;
    }
    let children_quiet = children_quiet(work_dir, stage_id, session_id);

    // Lock the directory so another Stop cannot count the same heartbeat while
    // the marker is being replaced.
    let scratch_fd = safe_open_dirfd(scratch).ok()?;
    flock_exclusive(&scratch_fd).ok()?;
    let path = if stage.unit_record.contract_session.as_deref() == Some(session_id) {
        contract_heartbeat_path(work_dir, stage_id)
    } else {
        heartbeat_path(work_dir, stage_id)
    };
    let heartbeat = read_heartbeat(&path).ok()?;
    if heartbeat.session_id != session_id || heartbeat.stage_id != stage_id {
        return None;
    }
    if let Some(answer) = dispute::dispute_block(
        work_dir,
        scratch,
        &scratch_fd,
        &stage,
        session_id,
        heartbeat.timestamp,
        children_quiet,
    ) {
        return answer;
    }
    let stop = IdleStop {
        work_dir,
        stage: &stage,
        session_id,
        scratch,
        scratch_fd: &scratch_fd,
        heartbeat: heartbeat.timestamp,
        children_quiet,
    };
    idle_block(&stop, background_tasks)
}

/// The stop of a session that no dispute holds.
struct IdleStop<'a> {
    work_dir: &'a Path,
    stage: &'a Stage,
    session_id: &'a str,
    scratch: &'a Path,
    scratch_fd: &'a OwnedFd,
    heartbeat: DateTime<Utc>,
    children_quiet: Option<bool>,
}

fn idle_block(stop: &IdleStop<'_>, background_tasks: u32) -> Option<String> {
    let IdleStop {
        work_dir,
        stage,
        session_id,
        ..
    } = *stop;
    let role = stop_role(stage, work_dir, session_id)?;
    if matches!(role, StopRole::StageWork) {
        if let Some(reason) =
            super::idle_stop_units::unit_stop_reason(work_dir, &stage.id, stop.scratch_fd)
        {
            return Some(json!({"decision": "block", "reason": reason}).to_string());
        }
    }
    let host_job_live = match load_current(work_dir, &stage.id) {
        // A check only the daemon asked for wakes no session when it ends.
        Ok(job) => {
            job.is_some_and(|job| !job.state.is_terminal() && !requested_only_by_autorun(&job))
        }
        Err(_) => true,
    };
    let (blocks_so_far, worked_since_last_block, background_notice_sent) =
        marker_facts(stop.scratch_fd, stop.heartbeat);
    let facts = StopFacts {
        owns_executing_stage: true,
        stage_session: matches!(role, StopRole::StageWork),
        children_quiet: stop.children_quiet,
        host_job_live,
        worked_since_last_block,
        blocks_so_far,
        background_tasks,
        background_notice_sent,
    };
    let reason = block_reason(role, work_dir, &stage.id, session_id, stop.scratch, &facts)?;
    // A block for background tasks leaves the count alone: the session is
    // waiting, not stuck. The notice is given once, so later stops of this
    // session wait without another block.
    let marker = Marker {
        count: blocks_so_far + u32::from(background_tasks == 0),
        timestamp: stop.heartbeat,
        background_notice_sent: background_notice_sent || background_tasks > 0,
    };
    write_marker(stop.scratch_fd, &marker).ok()?;
    Some(json!({"decision": "block", "reason": reason}).to_string())
}

enum StopRole {
    StageWork,
    ContractWriter,
}

fn block_reason(
    role: StopRole,
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    scratch: &Path,
    facts: &StopFacts,
) -> Option<String> {
    match role {
        StopRole::StageWork => decide(stage_id, facts),
        StopRole::ContractWriter => decide_writer(
            stage_id,
            &WriterStopFacts {
                frozen: writer::frozen(work_dir, stage_id),
                refused: writer::refused(scratch, session_id),
                children_quiet: facts.children_quiet,
                host_job_live: facts.host_job_live,
                worked_since_last_block: facts.worked_since_last_block,
                blocks_so_far: facts.blocks_so_far,
                background_tasks: facts.background_tasks,
            },
        ),
    }
}

/// The role of the session that owns this executing stage, if the hook handles it.
fn stop_role(stage: &Stage, work_dir: &Path, session_id: &str) -> Option<StopRole> {
    if stage.status != StageStatus::Executing {
        return None;
    }
    let in_stage_slot = stage.session.as_deref() == Some(session_id);
    let in_writer_slot = stage.unit_record.contract_session.as_deref() == Some(session_id);
    if !in_stage_slot && !in_writer_slot {
        return None;
    }
    let session = load_session_exact(work_dir, session_id).ok()??;
    match session.session_type {
        SessionType::Contract => Some(StopRole::ContractWriter),
        SessionType::Stage | SessionType::Knowledge if in_stage_slot => Some(StopRole::StageWork),
        _ => None,
    }
}

fn children_quiet(work_dir: &Path, stage_id: &str, session_id: &str) -> Option<bool> {
    match Orchestrator::session_child_disposition_in(work_dir, stage_id, session_id) {
        ChildDisposition::NoChildren => Some(true),
        ChildDisposition::Active => Some(false),
        ChildDisposition::Unknown(_) => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Marker {
    count: u32,
    timestamp: DateTime<Utc>,
    background_notice_sent: bool,
}

fn read_marker(scratch: &OwnedFd) -> Result<Option<Marker>> {
    let bytes = match read_bounded_at(scratch, Path::new(MARKER_NAME), MAX_MARKER_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if is_not_found(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut lines = std::str::from_utf8(&bytes)?.lines();
    let count = lines
        .next()
        .context("missing idle-stop block count")?
        .parse()?;
    let timestamp = lines
        .next()
        .context("missing idle-stop timestamp")?
        .parse()?;
    let background_notice_sent = match lines.next().context("missing idle-stop notice flag")? {
        "0" => false,
        "1" => true,
        other => anyhow::bail!("invalid idle-stop notice flag {other:?}"),
    };
    anyhow::ensure!(lines.next().is_none(), "extra lines in idle-stop marker");
    Ok(Some(Marker {
        count,
        timestamp,
        background_notice_sent,
    }))
}

/// Block count, whether the heartbeat moved since the last block, and whether
/// the background notice was sent. An unreadable marker counts as all spent.
fn marker_facts(scratch: &OwnedFd, timestamp: DateTime<Utc>) -> (u32, bool, bool) {
    match read_marker(scratch) {
        Ok(None) => (0, true, false),
        Ok(Some(marker)) => (
            marker.count,
            marker.timestamp != timestamp,
            marker.background_notice_sent,
        ),
        Err(_) => (MAX_IDLE_STOP_BLOCKS, false, true),
    }
}

fn write_marker(scratch: &OwnedFd, marker: &Marker) -> Result<()> {
    let content = format!(
        "{}\n{}\n{}\n",
        marker.count,
        marker.timestamp.to_rfc3339(),
        u8::from(marker.background_notice_sent)
    );
    publish_in_dir(
        scratch,
        OsStr::new(MARKER_NAME),
        content.as_bytes(),
        0o600,
        false,
    )
}

#[cfg(test)]
#[path = "idle_stop_tests.rs"]
mod tests;
