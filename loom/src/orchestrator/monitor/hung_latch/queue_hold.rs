//! The hold a stage's unit queue puts on its session's escalation.

use std::path::Path;

use chrono::{DateTime, Duration, Utc};

use crate::units::queue::{self, QueueEntry, UnitQueue, UnitState, Verdict, REFUSED_GRACE_SECS};
use crate::units::token;

/// Whether the stage's queue moves without its session: the session waits, and
/// its silence says nothing. False when the stage has no queue, when the queue or
/// its tokens cannot be read, when a Claude unit is admitted and not yet claimed
/// (only the session can spawn it, so a silent session is then replaced, CU6), and
/// when nothing in the queue moves by itself.
///
/// The hold has no deadline: a check's job has a timeout and its lost runs are
/// counted, a working limit grows back by time, and a ceiling frees with the
/// units that fill it.
pub(crate) fn queue_holds_session(work_dir: &Path, stage_id: &str, now: DateTime<Utc>) -> bool {
    let queue = match queue::load(work_dir, stage_id) {
        Ok(Some(queue)) => queue,
        Ok(None) => return false,
        Err(error) => return unreadable(stage_id, &error),
    };
    if !moves_by_itself(&queue, now) {
        return false;
    }
    // Read after the queue, so that the token of a unit admitted between the two
    // reads is seen.
    match token::admitted(work_dir, stage_id) {
        Ok(tokens) => tokens.is_empty(),
        Err(error) => unreadable(stage_id, &error),
    }
}

fn unreadable(stage_id: &str, error: &anyhow::Error) -> bool {
    tracing::debug!(
        stage_id = %stage_id,
        error = %format!("{error:#}"),
        "cannot read the stage's unit queue; its session's stall is not held",
    );
    false
}

fn moves_by_itself(queue: &UnitQueue, now: DateTime<Utc>) -> bool {
    queue.units.iter().any(|entry| entry_moves(entry, now))
}

/// A check that runs or waits for its slot or a quiet tick, or a unit that waits
/// for room. A started unit is left out: its running worker holds the session. A
/// unit that waits on `after` alone moves only when another entry does.
fn entry_moves(entry: &QueueEntry, now: DateTime<Utc>) -> bool {
    match entry.state {
        UnitState::Ended => matches!(
            entry.verdict,
            Some(Verdict::Checking | Verdict::Unconfirmed)
        ),
        UnitState::Waiting => {
            entry.ready_since.is_some()
                && !entry.held
                && entry.refused.as_ref().is_none_or(|refusal| {
                    now.signed_duration_since(refusal.since) < Duration::seconds(REFUSED_GRACE_SECS)
                })
        }
        UnitState::Admitted | UnitState::Started => false,
    }
}

#[cfg(test)]
#[path = "queue_hold_tests.rs"]
pub(crate) mod tests;
