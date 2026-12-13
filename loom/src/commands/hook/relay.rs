//! `loom hook relay` — the trusted half of `loom-hooks/loom-relay.sh`.
//!
//! A confined session cannot write `.loom/work`. A loom command that has to
//! record something leaves a ticket in its scratch directory and prints one
//! `LOOM_RELAY_V1` line as its last stdout line. This helper runs from the
//! PostToolUse hook, outside the sandbox: it proves the Bash call ran inside
//! the session its environment names, verifies each ticket against its line,
//! and writes the request into the daemon inbox
//! (`doc/plans/PLAN-loom-state-confinement.md` section 7).
//!
//! The tool output is never trusted. A line only selects a ticket, and a
//! ticket only counts when it sits in this session's own scratch directory and
//! matches the line's size and hash. Attribution comes from the environment,
//! never from the ticket. A control ticket also needs the lead's call marker
//! (`loom hook run loom-relay-guard`) and a modification time inside the call,
//! so a ticket planted earlier is never relayed as the lead's; a control
//! ticket refused because a subagent printed it is deleted. Every refusal is
//! reported; a line with no ticket behind it (a test fixture, an echoed
//! transcript) is dropped silently.
//!
//! Output that never reaches the hook would otherwise strand a ticket on disk
//! for good, so each call also sweeps the leftovers its session accumulated
//! (`sweep`), on the same session proof and the same command-derived kinds.
//!
//! After it writes a check or completion request it also records the review
//! round of each reviewer that handed back with no stop event, as the asking
//! session cannot write the round store. The entries go first because this
//! helper runs under a time limit: a kill then loses only that sweep. The
//! daemon reads the rounds at the end of a completion run.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::Utc;
use serde_json::Value;

use crate::commands::hook::review_harvest::sweep_handed_back_reviewers;
use crate::context::hook_target::non_empty_env;
use crate::daemon::caller_is_inside_session;
use crate::fs::inbox::{write_entry, WriteOutcome};
use crate::fs::session_files::load_session_exact;
use crate::models::session::SessionStatus;
use crate::relay::{
    scratch_root_from_env, session_dir, validate_session_dir, AgentRole, InboxEntry, RelayLine,
    RequestKind, Ticket, MAX_PENDING_ENTRIES,
};

mod admission;
mod output;
mod sweep;
mod ticket_check;

use ticket_check::{consume, ticket_path};

/// Longest hook payload read from stdin. Claude Code persists a large tool
/// output to a file and inlines only a preview, so a real payload is far
/// smaller; the bound only keeps a pathological one out of memory.
const MAX_STDIN_BYTES: u64 = 8 * 1024 * 1024;

/// Wire version of the inbox entries written here (`relay::InboxEntry`).
const INBOX_ENTRY_VERSION: u32 = 1;

/// Everything the relay reads from its process environment, captured once so
/// the logic below never touches `std::env` and tests need none.
#[derive(Debug, Clone)]
struct RelayEnv {
    /// `LOOM_SESSION_ID`: the session the Bash call claims to run in.
    session_id: String,
    /// `LOOM_STAGE_ID`: the stage every entry is attributed to.
    stage_id: String,
    /// `LOOM_SCRATCH_DIR`: where the CLI left its tickets.
    scratch_dir: PathBuf,
    /// The scratch root loom derives itself; `scratch_dir` must be
    /// `<scratch_root>/<session_id>`.
    scratch_root: PathBuf,
    /// `$HOME/.claude/projects`, the only root a persisted output file may
    /// resolve under.
    projects_root: PathBuf,
    /// The operator's uid, which must own the scratch directory and tickets.
    uid: u32,
    /// This process's pid, which must lie inside the session's process tree.
    pid: u32,
}

impl RelayEnv {
    /// Capture the snapshot, or name what makes it impossible.
    fn from_process() -> Result<Self, String> {
        let required = |name: &str| non_empty_env(name).ok_or_else(|| format!("{name} is not set"));
        let scratch_root = scratch_root_from_env().map_err(|error| format!("{error:#}"))?;
        let home = dirs::home_dir().ok_or("the home directory could not be determined")?;
        Ok(RelayEnv {
            session_id: required("LOOM_SESSION_ID")?,
            stage_id: required("LOOM_STAGE_ID")?,
            scratch_dir: PathBuf::from(required("LOOM_SCRATCH_DIR")?),
            scratch_root,
            projects_root: home.join(".claude").join("projects"),
            // SAFETY: `getuid` has no preconditions and cannot fail.
            uid: unsafe { libc::getuid() },
            pid: std::process::id(),
        })
    }
}

/// `LOOM_WORK_DIR`, canonicalized: inside a worktree it can name the `.loom/work`
/// symlink, and the inbox writer opens its root without following one.
fn work_dir_from_env() -> Result<PathBuf, String> {
    let raw = non_empty_env("LOOM_WORK_DIR").ok_or("LOOM_WORK_DIR is not set")?;
    std::fs::canonicalize(&raw)
        .map_err(|error| format!("LOOM_WORK_DIR {raw} does not resolve: {error}"))
}

/// Relay every ticketed `LOOM_RELAY_V1` line in the PostToolUse payload on
/// stdin, plus every sweepable ticket an earlier call left behind. Always
/// `Ok(())`: a PostToolUse hook has nothing to fail, only something to say,
/// and every refusal is said in the reply.
pub fn relay(allowed_kinds: &str) -> Result<()> {
    let mut raw = Vec::new();
    let _ = std::io::stdin()
        .lock()
        .take(MAX_STDIN_BYTES)
        .read_to_end(&mut raw);
    let allowed = parse_allowed_kinds(allowed_kinds);
    let context = RelayEnv::from_process()
        .and_then(|env| work_dir_from_env().map(|work_dir| (env, work_dir)));
    let reply = match context {
        Ok((env, work_dir)) => relay_payload(&raw, &env, &work_dir, &allowed),
        Err(reason) => unavailable(&raw, &reason),
    };
    if let Some(message) = reply {
        println!("{}", hook_reply(&message));
    }
    Ok(())
}

/// The kinds the hook derived from the Bash command. An unknown name is
/// dropped: the hook ships with this binary, so dropping can only narrow what
/// is relayed.
fn parse_allowed_kinds(csv: &str) -> Vec<RequestKind> {
    csv.split(',')
        .filter_map(|name| name.parse().ok())
        .collect()
}

/// Without a usable environment nothing can be relayed; say so only when the
/// inline output carries a relay line.
fn unavailable(raw: &[u8], reason: &str) -> Option<String> {
    let payload: Value = serde_json::from_slice(raw).ok()?;
    let lines = RelayLine::extract(&output::inline_text(&payload));
    (!lines.is_empty()).then(|| {
        format!(
            "LOOM relay: unavailable ({reason}), so nothing was relayed. Stop and report it; do not retry."
        )
    })
}

/// The testable core: relay the ticketed lines in `payload`, and the tickets
/// earlier calls left behind, for the session `env` names, into the inbox
/// under `work_dir`. `None` means print nothing.
fn relay_payload(
    payload: &[u8],
    env: &RelayEnv,
    work_dir: &Path,
    allowed: &[RequestKind],
) -> Option<String> {
    let Ok(value) = serde_json::from_slice::<Value>(payload) else {
        return Some(
            "LOOM relay: the hook payload was not readable JSON, so nothing was relayed."
                .to_string(),
        );
    };
    if value.get("tool_name").and_then(Value::as_str) != Some("Bash") {
        return None;
    }
    let reply = relay_bash_call(&value, env, work_dir, allowed);
    admission::discard_call_marker(
        &env.scratch_dir,
        value.get("tool_use_id").and_then(Value::as_str),
    );
    reply
}

/// Relay one Bash call's ticketed lines and the leftovers its session holds.
fn relay_bash_call(
    value: &Value,
    env: &RelayEnv,
    work_dir: &Path,
    allowed: &[RequestKind],
) -> Option<String> {
    let collected = output::collect(value, &env.projects_root);
    let ticketed = RelayLine::extract_where(&collected.text, |line| {
        ticket_path(&env.scratch_dir, line)
            .symlink_metadata()
            .is_ok()
    });
    let leftover = sweep::candidates(&env.scratch_dir, &ticketed, allowed);

    let mut report = Vec::new();
    if let Some(refusal) = collected.persisted_refusal {
        if !allowed.is_empty() || !ticketed.is_empty() {
            report.push(refusal);
        }
    }
    if !ticketed.is_empty() || !leftover.is_empty() {
        report.extend(relay_requests(
            &ticketed, &leftover, value, env, work_dir, allowed,
        ));
    }
    (!report.is_empty()).then(|| report.join("\n"))
}

/// Prove the session once, then relay each ticketed line on its own and
/// sweep up whatever tickets an earlier call left behind.
fn relay_requests(
    lines: &[RelayLine],
    leftover: &[sweep::Candidate],
    payload: &Value,
    env: &RelayEnv,
    work_dir: &Path,
    allowed: &[RequestKind],
) -> Vec<String> {
    if let Err(reason) = prove_session(env, work_dir).and_then(|()| check_scratch_dir(env)) {
        let labels: Vec<String> = lines
            .iter()
            .map(label)
            .chain(leftover.iter().map(sweep::Candidate::label))
            .collect();
        return vec![format!(
            "LOOM relay: refused {}: {reason}",
            labels.join(", ")
        )];
    }
    let request = Request {
        env,
        work_dir,
        allowed,
        agent: admission::agent_role(payload),
        tool_use_id: payload
            .get("tool_use_id")
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    let mut report: Vec<String> = lines.iter().map(|line| request.relay_one(line)).collect();
    report.extend(sweep::recover(&request, leftover));
    if relays_a_gated_request(lines, leftover, allowed) {
        sweep_handed_back_reviewers(work_dir, &env.stage_id, &env.session_id);
    }
    report
}

/// Whether this call relays a check or a completion. A leftover ticket's kind
/// is still unread here, so any leftover counts when the command writes one of
/// the two; the extra sweep records nothing twice.
fn relays_a_gated_request(
    lines: &[RelayLine],
    leftover: &[sweep::Candidate],
    allowed: &[RequestKind],
) -> bool {
    let gated = |kind: &RequestKind| {
        matches!(kind, RequestKind::Check | RequestKind::Complete) && allowed.contains(kind)
    };
    lines.iter().any(|line| gated(&line.kind))
        || (!leftover.is_empty() && allowed.iter().any(gated))
}

/// This process must lie inside the session's own process tree, and the
/// session record must be Running for the stage the environment names.
fn prove_session(env: &RelayEnv, work_dir: &Path) -> Result<(), String> {
    if !caller_is_inside_session(work_dir, &env.session_id, env.pid) {
        return Err(format!(
            "this Bash call is not running inside session {}. A teammate outside the lead's \
             process tree cannot relay requests: send the note to the lead instead",
            env.session_id
        ));
    }
    match load_session_exact(work_dir, &env.session_id) {
        Ok(Some(session))
            if session.status == SessionStatus::Running
                && session.stage_id.as_deref() == Some(env.stage_id.as_str()) =>
        {
            Ok(())
        }
        Ok(_) => Err(format!(
            "session {} is not a Running session of stage {}",
            env.session_id, env.stage_id
        )),
        Err(error) => Err(format!(
            "session {} could not be read: {error:#}",
            env.session_id
        )),
    }
}

/// The scratch directory must be the one loom derives for this session: a
/// real 0700 directory the operator owns.
fn check_scratch_dir(env: &RelayEnv) -> Result<(), String> {
    let expected =
        session_dir(&env.scratch_root, &env.session_id).map_err(|error| format!("{error:#}"))?;
    if env.scratch_dir != expected {
        return Err(format!(
            "LOOM_SCRATCH_DIR {} is not this session's scratch directory {}",
            env.scratch_dir.display(),
            expected.display()
        ));
    }
    validate_session_dir(&env.scratch_dir, &env.session_id, env.uid)
        .map_err(|error| format!("{error:#}"))
}

/// One tool call's relay context, shared by every line it carries.
struct Request<'a> {
    env: &'a RelayEnv,
    work_dir: &'a Path,
    allowed: &'a [RequestKind],
    agent: AgentRole,
    tool_use_id: Option<String>,
}

impl Request<'_> {
    /// Write one verified ticket into this session's inbox and consume its
    /// file. Shared by the line path and the sweep, which differ only in how
    /// the ticket was found and so in how the reply words it.
    fn record(&self, ticket: Ticket, source: sweep::Source) -> sweep::Recorded {
        let label = ticket_label(ticket.kind, &ticket.id);
        let ticket_file = ticket_check::ticket_file(&self.env.scratch_dir, &ticket.id);
        let entry = InboxEntry {
            v: INBOX_ENTRY_VERSION,
            id: ticket.id,
            kind: ticket.kind,
            relayed_at: Utc::now(),
            session_id: self.env.session_id.clone(),
            stage_id: self.env.stage_id.clone(),
            agent: self.agent,
            tool_use_id: self.tool_use_id.clone(),
            payload: ticket.payload,
        };
        match write_entry(self.work_dir, &entry) {
            Ok(WriteOutcome::Written) => sweep::Recorded::Reply(format!(
                "LOOM relay: received {label} {}{}",
                source.note(),
                consume(&ticket_file)
            )),
            Ok(WriteOutcome::AlreadyRelayed) => sweep::Recorded::Reply(format!(
                "LOOM relay: {label} was already relayed; nothing new was recorded{}",
                consume(&ticket_file)
            )),
            Ok(WriteOutcome::Capacity) => sweep::Recorded::Full(format!(
                "LOOM relay: refused {label}: the session inbox already holds \
                 {MAX_PENDING_ENTRIES} pending requests, so the daemon is not draining it. \
                 Stop and report it; do not retry."
            )),
            Err(error) => sweep::Recorded::Reply(format!(
                "LOOM relay: failed to record {label}: {error:#}. Stop and report it; do not retry."
            )),
        }
    }
}

/// `<kind> <first 8 id characters>`, the id prefix the CLI prints.
fn ticket_label(kind: RequestKind, id: &str) -> String {
    format!("{kind} {}", &id[..8])
}

fn label(line: &RelayLine) -> String {
    ticket_label(line.kind, &line.id)
}

fn hook_reply(message: &str) -> String {
    serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "additionalContext": message,
        }
    })
    .to_string()
}

#[cfg(test)]
mod provenance_contract_tests;
#[cfg(test)]
mod tests;
