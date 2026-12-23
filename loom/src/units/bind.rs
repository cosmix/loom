//! Binding Claude starts to their queue entries (common.md CU3, CU4).

use super::queue::UnitQueue;
use anyhow::Result;
use chrono::{DateTime, Utc};
use std::path::Path;

/// Seconds after its claim before a token with no bound start is given back
/// (no start row of its agent type) or its entry becomes unbound (one exists).
pub const CLAIM_GRACE_SECS: i64 = 120;
/// The most of a worker transcript the binding reads to find the prompt row.
pub const MAX_HEAD_BYTES: u64 = 256 * 1024;

/// One start row bound to a claimed token.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub unit_id: String,
    pub agent_id: String,
    pub started_at: DateTime<Utc>,
}

/// A claimed entry whose start row could not be tied to it: it moves to
/// Started with Worker::Unbound { agent_type, since }.
#[derive(Debug, Clone, PartialEq)]
pub struct UnboundStart {
    pub unit_id: String,
    pub agent_type: String,
    pub since: DateTime<Utc>,
}

/// How a started Claude entry's worker ended.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeEnd {
    /// The lifecycle record says it succeeded, or its transcript holds a handback.
    /// For an unbound entry: every unbound start row of its agent type has ended.
    Returned,
    /// Its transcript ends on an API error, or it left no stop, no handback and
    /// no transcript growth.
    Failed(String),
    Cancelled(String),
    /// Its start row belongs to a session that no longer holds the stage (CU4);
    /// for an unbound entry, the session holds no unbound start row of its type.
    Lost,
}

/// What one tick learns about the stage's Claude entries. The tick applies it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BindReport {
    /// By prompt head, or the one unbound entry paired with the one unbound row of its type.
    pub bindings: Vec<Binding>,
    /// Unit ids whose claimed token the tick gives back with `token::give_back`:
    /// past the grace with no start row of its agent type.
    pub give_backs: Vec<String>,
    /// Entries that become unbound this tick.
    pub unbound: Vec<UnboundStart>,
    /// Agent ids of start rows past the grace whose prompt row could not be read
    /// or named no token; the daemon logs each.
    pub unread_rows: Vec<String>,
    /// Started Claude entries whose worker ended, by unit id.
    pub ended: Vec<(String, ClaudeEnd)>,
}

/// Reads the stage's start rows of `loom_session_id`, the tokens and the worker
/// transcripts. It never writes the queue; the one token it moves is an admitted
/// one whose worker already runs (a start later than the give-back), which it claims.
pub fn bind_starts(
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
    queue: &UnitQueue,
    now: DateTime<Utc>,
) -> Result<BindReport> {
    let _ = (work_dir, stage_id, loom_session_id, queue, now);
    todo!("replaced by stage claude-units")
}

/// Applies `bindings` and `unbound` of a report to the queue. The tick calls it
/// inside its `queue::update` closure.
pub fn apply_report(queue: &mut UnitQueue, report: &BindReport) {
    let _ = (queue, report);
    todo!("replaced by stage claude-units")
}
