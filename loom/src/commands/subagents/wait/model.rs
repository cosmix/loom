use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::native_worker::model::Provider;
use crate::process::ProcessIdentity;
use crate::subagent_lifecycle::WorkerIdentity;

pub const WAIT_SCHEMA_VERSION: u16 = 2;
pub const EXIT_TIMEOUT: i32 = 2;
pub const EXIT_WORKER_TERMINAL: i32 = 3;
pub const EXIT_BUSY: i32 = 4;
pub const EXIT_UNKNOWN: i32 = 5;
pub const EXIT_STALLED: i32 = 6;
pub const EXIT_DRAINED: i32 = 7;
pub const EXIT_DECIDE: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerKind {
    Claude,
    Codex,
    Agy,
}

impl WorkerKind {
    /// The native provider of this kind; `None` for a Claude subagent.
    pub fn provider(self) -> Option<Provider> {
        match self {
            Self::Claude => None,
            Self::Codex => Some(Provider::Codex),
            Self::Agy => Some(Provider::Agy),
        }
    }

    /// The selector prefix of this kind.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Agy => "agy",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WorkerSpec {
    pub kind: WorkerKind,
    pub id: String,
}

impl FromStr for WorkerSpec {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        let Some((kind, id)) = value.split_once(':') else {
            bail!("worker must use claude:<agent-id>, codex:<unit-id> or agy:<unit-id>");
        };
        let kind = match kind {
            "claude" => WorkerKind::Claude,
            "codex" => WorkerKind::Codex,
            "agy" => WorkerKind::Agy,
            _ => bail!("worker kind must be 'claude', 'codex' or 'agy'"),
        };
        if kind == WorkerKind::Claude && is_named_spawn_id(id) {
            bail!(
                "named spawns cannot be watched: spawn the subagent without `name`, or wait for its Agent-tool completion notice"
            );
        }
        if !crate::agent_state::is_safe_id(id) {
            bail!("worker id is empty or unsafe");
        }
        Ok(Self {
            kind,
            id: id.to_owned(),
        })
    }
}

/// Whether `id` has the named-spawn form `<name>@session-<hex>` with a safe
/// name, which has no `agent-<id>.jsonl` transcript to follow.
fn is_named_spawn_id(id: &str) -> bool {
    id.split_once("@session-").is_some_and(|(name, hex)| {
        crate::agent_state::is_safe_id(name)
            && !hex.is_empty()
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// A plain id's transcript is `agent-<id>.jsonl`.
pub fn resolve_claude_transcript(subagents_dir: &Path, id: &str) -> Result<PathBuf> {
    let path = subagents_dir.join(format!("agent-{id}.jsonl"));
    std::fs::canonicalize(&path).context("canonicalizing Claude transcript")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceReference {
    pub source: String,
    pub path: PathBuf,
    pub identity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundWorker {
    pub worker: WorkerSpec,
    /// `None` for a native worker, which is read from its own record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle_identity: Option<WorkerIdentity>,
    /// `<stage_id>/<invocation_id>` of the native record the worker is bound to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_invocation: Option<String>,
    pub evidence: Vec<EvidenceReference>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitIdentity {
    pub canonical_repo: PathBuf,
    pub canonical_worktree: PathBuf,
    pub stage_id: String,
    pub loom_session_id: String,
    pub parent_session_id: String,
    pub workers: Vec<BoundWorker>,
}

impl WaitIdentity {
    pub fn worker_specs(&self) -> Vec<WorkerSpec> {
        self.workers
            .iter()
            .map(|bound| bound.worker.clone())
            .collect()
    }

    pub fn evidence(&self) -> Vec<EvidenceReference> {
        self.workers
            .iter()
            .flat_map(|bound| bound.evidence.clone())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootDeadline {
    pub boot_id: String,
    pub monotonic_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseOwner {
    pub pid: u32,
    pub start_time: Option<u64>,
}

impl From<ProcessIdentity> for LeaseOwner {
    fn from(value: ProcessIdentity) -> Self {
        Self {
            pid: value.pid,
            start_time: value.start_time,
        }
    }
}

impl From<LeaseOwner> for ProcessIdentity {
    fn from(value: LeaseOwner) -> Self {
        Self {
            pid: value.pid,
            start_time: value.start_time,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalOutcome {
    Succeeded,
    TimedOut,
    Failed,
    Cancelled,
    /// A bound worker was alive but made no observable progress within its
    /// stall budget. Distinct from `TimedOut`, which only says the wait's own
    /// deadline passed and proves nothing about any worker.
    Stalled,
    Unknown,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitLease {
    pub schema_version: u16,
    pub wait_id: String,
    pub canonical_repo: PathBuf,
    pub source_revision: String,
    pub identity: WaitIdentity,
    pub deadline: BootDeadline,
    pub owner: LeaseOwner,
    pub terminal_result: Option<TerminalOutcome>,
    pub finished_unix_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventOutcome {
    Waiting,
    Succeeded,
    TimedOut,
    Failed,
    Cancelled,
    AlreadyWaiting,
    Busy,
    Stalled,
    Admitted,
    Drained,
    Decide,
    Unknown,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitEvent {
    pub schema_version: u16,
    pub wait_id: String,
    pub parent_session_id: String,
    pub loom_session_id: String,
    pub workers: Vec<WorkerSpec>,
    pub deadline: BootDeadline,
    pub outcome: EventOutcome,
    pub evidence: Vec<EvidenceReference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<String>,
}

pub fn exit_code(outcome: &EventOutcome) -> i32 {
    match outcome {
        EventOutcome::Waiting | EventOutcome::Succeeded | EventOutcome::Admitted => 0,
        EventOutcome::TimedOut => EXIT_TIMEOUT,
        EventOutcome::Failed | EventOutcome::Cancelled => EXIT_WORKER_TERMINAL,
        EventOutcome::AlreadyWaiting | EventOutcome::Busy => EXIT_BUSY,
        EventOutcome::Stalled => EXIT_STALLED,
        EventOutcome::Drained => EXIT_DRAINED,
        EventOutcome::Decide => EXIT_DECIDE,
        EventOutcome::Unknown | EventOutcome::Interrupted => EXIT_UNKNOWN,
    }
}
