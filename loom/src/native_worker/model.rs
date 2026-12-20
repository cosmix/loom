//! Persistent records and derived state for native workers.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub use super::ids::{
    EOF_GRACE_SECS, INTERRUPT_GRACE_SECS, MAX_ACTIVE_PER_STAGE, MAX_BRIEF_BYTES, MAX_FRAME_BYTES,
    MAX_MESSAGE_BYTES, MAX_PREDECESSORS, MAX_QUEUED_MESSAGES, MAX_QUEUED_PER_STAGE,
    MAX_RECORD_BYTES, NATIVE_DEADLINE_SECS, PROGRESS_EVENT_INTERVAL_SECS, REAP_GRACE_SECS,
    REPORT_DEFAULT_BYTES, SETTLEMENT_RESERVE_BYTES, SETTLEMENT_TEXT_BYTES,
};

/// The provider that runs a native worker unit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Codex,
    Agy,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Agy => "agy",
        }
    }

    /// `codex:<unit>` -> `Some((Codex, "<unit>"))`, `agy:<unit>` -> `Some((Agy, "<unit>"))`,
    /// anything else (other prefix, no colon, empty unit) -> None. No unit-id validation.
    pub fn parse_selector(value: &str) -> Option<(Provider, &str)> {
        let (prefix, unit) = value.split_once(':')?;
        if unit.is_empty() {
            return None;
        }
        let provider = match prefix {
            "codex" => Self::Codex,
            "agy" => Self::Agy,
            _ => return None,
        };
        Some((provider, unit))
    }

    /// `<provider>:<unit>`
    pub fn selector(self, unit: &str) -> String {
        format!("{}:{unit}", self.as_str())
    }

    /// serde skip predicate: a Codex record keeps the bytes it has today.
    pub fn is_codex(&self) -> bool {
        matches!(self, Self::Codex)
    }
}

impl std::fmt::Display for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Provider {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "codex" => Ok(Self::Codex),
            "agy" => Ok(Self::Agy),
            _ => Err(format!("unknown provider '{value}'")),
        }
    }
}

/// The one text every refusal of a wrong-prefix `--worker` selector prints.
pub fn provider_mismatch(selector: Provider, actual: Provider, unit: &str) -> String {
    format!(
        "{} does not match the unit's provider; use --worker {}",
        selector.selector(unit),
        actual.selector(unit)
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeManifest {
    pub v: u32,
    pub stage_id: String,
    pub unit_id: String,
    pub invocation_id: String,
    pub owner_session_id: String,
    pub workspace_root: PathBuf,
    pub brief_path: PathBuf,
    pub brief_sha256: String,
    pub model: String,
    pub effort: String,
    pub deadline_secs: u64,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Provider::is_codex")]
    pub provider: Provider,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Chained after predecessors and not yet started; sorts lowest so the fold's
    /// `max` never lowers a later phase to it.
    Queued,
    Admitted,
    Starting,
    Running,
    Finalizing,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Succeeded,
    Failed,
    Cancelled,
    TimedOut,
    Unknown,
}

impl Outcome {
    /// The serialized (snake_case) name, as messages quote it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timed_out",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ownership {
    Held,
    Released,
    Unverified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    Steer,
    NextTurn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageState {
    Queued,
    Dispatching,
    Delivered,
    Rejected,
    CancelledBeforeDelivery,
    DeliveryUnknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRecord {
    pub seq: u64,
    pub at: DateTime<Utc>,
    pub event: NativeEvent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NativeEvent {
    Admitted,
    /// Written by the daemon with `Admitted` for a chained start: the invocation waits
    /// until every predecessor succeeded and released ownership.
    Queued {
        after: Vec<Predecessor>,
    },
    /// Written by the daemon once, just before it spawns a queued invocation's supervisor.
    Dequeued,
    BoundaryCreated,
    ThreadStarted {
        thread_id: String,
    },
    TurnStarted {
        turn_id: String,
    },
    TurnCompleted {
        turn_id: String,
        status: String,
    },
    /// Token usage of one answered agy prompt, written once per `session/prompt`.
    Usage {
        turn_id: String,
        model: String,
        effort: String,
        input: u64,
        cache_read: u64,
        cache_write: u64,
        output: u64,
        thought: u64,
    },
    Message {
        message_id: String,
        state: MessageState,
        turn_id: Option<String>,
        detail: Option<String>,
    },
    ServerRequestRefused {
        method: String,
    },
    CancelRequested {
        reason: String,
    },
    DeadlineExpired,
    ReportStored {
        bytes: u64,
        sha256: String,
        complete: bool,
    },
    Progress,
    Terminal {
        outcome: Outcome,
        reason: String,
    },
    OwnershipReleased {
        by: String,
    },
    OwnershipUnverified {
        detail: String,
    },
}

impl NativeEvent {
    /// Whether the event settles the invocation; these may use the journal's reserve.
    pub fn is_settlement(&self) -> bool {
        matches!(
            self,
            Self::Terminal { .. }
                | Self::OwnershipReleased { .. }
                | Self::OwnershipUnverified { .. }
        )
    }

    /// Cuts the free text of a settlement event so its JSON-escaped form is at most
    /// `SETTLEMENT_TEXT_BYTES` (control characters escape to six bytes), keeping
    /// each settlement record near that size however the text is spelled. A settling
    /// invocation writes at most three such records (terminal, release, operator
    /// release), which `SETTLEMENT_RESERVE_BYTES` holds. Other events are unchanged.
    pub fn clamp_settlement_text(mut self) -> Self {
        let text = match &mut self {
            Self::Terminal { reason, .. } => reason,
            Self::OwnershipReleased { by } => by,
            Self::OwnershipUnverified { detail } => detail,
            _ => return self,
        };
        let mut escaped = 0;
        let cut = text.char_indices().find_map(|(index, ch)| {
            escaped += json_escaped_len(ch);
            (escaped > SETTLEMENT_TEXT_BYTES).then_some(index)
        });
        if let Some(cut) = cut {
            text.truncate(cut);
        }
        self
    }
}

/// Bytes `ch` takes inside a JSON string literal, as `serde_json` writes it.
fn json_escaped_len(ch: char) -> usize {
    serde_json::to_string(&ch).map_or(ch.len_utf8(), |json| json.len() - 2)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryIdentity {
    pub supervisor_pid: i32,
    pub supervisor_start: String,
    pub boundary_pid: i32,
    pub pid_namespace: u64,
    pub boot_id: String,
    /// The macOS boundary's identity; absent (and not serialized) on Linux,
    /// where `pid_namespace` names the boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<MacIdentity>,
}

/// What names one macOS boundary: its leader started a fresh session, so the
/// leader's pid is the session id and the process group id, and every process
/// it starts inherits the invocation marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacIdentity {
    /// The validated invocation id (`ids::validate_invocation_id`).
    pub invocation: String,
    /// Pid of the leader, which is also its session and process group id.
    pub session: u32,
    /// The leader's start time as `process::process_start_time` renders it.
    pub leader_start: String,
    /// `process::boot_id::os_boot_id()` at launch.
    pub boot_id: String,
    /// The private invocation root `<stage cache>/native/<invocation>`.
    pub scratch_root: PathBuf,
}

impl MacIdentity {
    /// The session, group and exact marker entry the boundary's processes keep.
    pub fn mark(&self) -> crate::native_worker::boundary::quiescence_scan::BoundaryMark {
        use crate::native_worker::boundary::quiescence_scan::{BoundaryMark, BOUNDARY_MARKER_VAR};
        BoundaryMark {
            sid: self.session,
            pgid: self.session,
            marker: format!("{BOUNDARY_MARKER_VAR}={}", self.invocation),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancelRequest {
    pub reason: String,
    pub requested_at: DateTime<Utc>,
    pub by: String,
}

/// One invocation a queued unit waits for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Predecessor {
    pub unit_id: String,
    pub invocation_id: String,
    #[serde(default, skip_serializing_if = "Provider::is_codex")]
    pub provider: Provider,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlMessage {
    pub message_id: String,
    pub delivery: Delivery,
    pub text: String,
    pub sha256: String,
    pub accepted_at: DateTime<Utc>,
}

/// Folded view of one invocation, built by the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeUnitState {
    pub manifest: NativeManifest,
    pub phase: Phase,
    pub outcome: Option<Outcome>,
    pub outcome_reason: Option<String>,
    pub ownership: Ownership,
    pub thread_id: Option<String>,
    pub cancel_requested: bool,
    pub last_progress_at: DateTime<Utc>,
    pub report: Option<ReportInfo>,
    pub messages: Vec<MessageInfo>,
    /// Predecessors of a chained unit; empty for an unchained one.
    pub after: Vec<Predecessor>,
    /// When the unit could first start: `manifest.created_at`, or the `Dequeued` time.
    pub startable_since: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportInfo {
    pub bytes: u64,
    pub sha256: String,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageInfo {
    pub message_id: String,
    pub state: MessageState,
    pub turn_id: Option<String>,
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
