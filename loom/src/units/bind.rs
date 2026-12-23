//! Binding Claude starts to their queue entries (common.md CU3, CU4).

use std::path::Path;

use anyhow::{ensure, Result};
use chrono::{DateTime, Utc};

use super::queue::{QueueEntry, UnitQueue, UnitState, Worker};
use crate::provider_data::ledger::read_ledger_text;
use crate::subagent_lifecycle::claude_running::started_workers;
use crate::subagent_lifecycle::replay;

mod ends;
mod tick;

use tick::{unbound_entries, Tick};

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
    /// Started entries whose worker's prompt does not name them (paired by
    /// elimination), now bound to the start whose prompt does.
    pub rebindings: Vec<Binding>,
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
    let tick = Tick {
        work_dir,
        stage_id,
        loom_session_id,
        now,
    };
    // Tokens before rows: a worker whose claim is seen here has its row read below.
    let mut tokens = tick.live_tokens(queue)?;
    ensure_starts_readable(work_dir, stage_id)?;
    let workers = started_workers(work_dir, stage_id, loom_session_id);
    let mut report = BindReport::default();
    let mut earlier = unbound_entries(queue);

    let rows = tick.bind_by_head(queue, &workers, &earlier, &mut tokens, &mut report);
    earlier.retain(|start| !report.bindings.iter().any(|b| b.unit_id == start.unit_id));
    let rows = tick.drop_rows_of_other_units(queue, rows, &earlier, &tokens.pending);
    let waiting = tick.expire_claims(tokens.pending, &rows, &mut report);

    let index = match replay(work_dir) {
        Ok(index) => Some(index),
        Err(error) => {
            tracing::warn!(stage_id, error = %format!("{error:#}"),
                "Cannot read the subagent lifecycle; no unit's end is reported");
            None
        }
    };
    tick.settle_unbound(&earlier, &rows, &waiting, index.as_ref(), &mut report);
    if let Some(index) = &index {
        tick.end_bound(queue, &workers, index, &mut report);
    }
    Ok(report)
}

/// `started_workers` reads a refused or oversized ledger as no rows, which here
/// would give back claimed tokens and lose running workers. A missing one is
/// a stage with no start yet.
fn ensure_starts_readable(work_dir: &Path, stage_id: &str) -> Result<()> {
    let ledger = work_dir
        .join("subagents")
        .join(stage_id)
        .join("starts.jsonl");
    let missing = matches!(ledger.symlink_metadata(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound);
    ensure!(
        missing || read_ledger_text(&ledger).is_some(),
        "cannot read the start rows in {}",
        ledger.display()
    );
    Ok(())
}

/// Applies `bindings` and `unbound` of a report to the queue. The tick calls it
/// inside its `queue::update` closure.
pub fn apply_report(queue: &mut UnitQueue, report: &BindReport) {
    // Bindings first: an entry that is unbound and paired in one report is then
    // Started with its agent, and the second loop leaves it alone.
    for binding in &report.bindings {
        let open = |entry: &&mut QueueEntry| {
            entry.state == UnitState::Admitted
                || (entry.state == UnitState::Started
                    && matches!(entry.worker, Some(Worker::Unbound { .. })))
        };
        if let Some(entry) = entry_mut(queue, &binding.unit_id).filter(open) {
            entry.state = UnitState::Started;
            entry.started_at = Some(binding.started_at);
            entry.worker = Some(Worker::Claude {
                agent_id: binding.agent_id.clone(),
            });
        }
    }
    for binding in &report.rebindings {
        let paired = |entry: &&mut QueueEntry| {
            entry.state == UnitState::Started && matches!(entry.worker, Some(Worker::Claude { .. }))
        };
        if let Some(entry) = entry_mut(queue, &binding.unit_id).filter(paired) {
            entry.started_at = Some(binding.started_at);
            entry.worker = Some(Worker::Claude {
                agent_id: binding.agent_id.clone(),
            });
        }
    }
    for start in &report.unbound {
        let admitted = |entry: &&mut QueueEntry| entry.state == UnitState::Admitted;
        if let Some(entry) = entry_mut(queue, &start.unit_id).filter(admitted) {
            entry.state = UnitState::Started;
            entry.started_at = Some(start.since);
            entry.worker = Some(Worker::Unbound {
                agent_type: start.agent_type.clone(),
                since: start.since,
            });
        }
    }
}

fn entry_mut<'a>(queue: &'a mut UnitQueue, unit_id: &str) -> Option<&'a mut QueueEntry> {
    queue.units.iter_mut().find(|entry| entry.id == unit_id)
}

#[cfg(test)]
#[path = "bind_tests.rs"]
mod tests;
