//! Rooms across a planner restart.

use anyhow::{Context, Result};
use rusqlite::{params, Transaction};

use super::super::sql::select_rows;
use super::records::{self, ChatState, MessageState, PromptAnswer, PromptRow, TurnOutcome};
use crate::plan_session::bridge::EndCause;

// An open room can lose its session before its first turn. Keep the cause of
// that session ending until a terminal room end replaces it.
pub(super) const RESTART_CAUSE: &str = "planner_restart";
pub(super) const HOLDER_AWAY_CAUSE: &str = "holder_away";
pub(super) const PAUSED_CAUSE: &str = "paused";

/// What a bridge session's end does to its room, with the stored end cause.
enum RoomEnd {
    Dormant(&'static str),
    Ended(&'static str),
}

fn room_end(cause: Option<EndCause>, stopping: bool) -> RoomEnd {
    match cause {
        Some(EndCause::Draining) => RoomEnd::Dormant(RESTART_CAUSE),
        None if stopping => RoomEnd::Dormant(RESTART_CAUSE),
        Some(EndCause::GraceExpired) => RoomEnd::Dormant(HOLDER_AWAY_CAUSE),
        Some(EndCause::Paused) => RoomEnd::Dormant(PAUSED_CAUSE),
        Some(EndCause::Holder) => RoomEnd::Ended("holder"),
        Some(EndCause::Caller) => RoomEnd::Ended("caller"),
        Some(EndCause::Agent) => RoomEnd::Ended("agent"),
        None => RoomEnd::Ended("session_lost"),
    }
}

/// Whether this end leaves the chat open without a session.
pub(super) fn leaves_dormant(cause: Option<EndCause>, stopping: bool) -> bool {
    matches!(room_end(cause, stopping), RoomEnd::Dormant(_))
}

#[derive(Debug)]
pub struct Recovered {
    pub interrupted: Vec<String>,
    pub withdrawn: Vec<String>,
    pub requeued: Vec<String>,
    /// The bridge sessions of the rooms made dormant.
    pub sessions: Vec<String>,
}

/// Reset all rooms in the caller's startup transaction.
pub fn recover(tx: &Transaction<'_>, now: &str) -> Result<Recovered> {
    let (recovered, _) = make_dormant(tx, None, now, RESTART_CAUSE)?;
    Ok(recovered)
}

/// Apply a bridge session's end to its room. A drain returns the prompts it withdrew, for
/// the caller to close once the write has committed.
pub fn on_session_end(
    tx: &Transaction<'_>,
    chat: &str,
    cause: Option<EndCause>,
    stopping: bool,
    now: &str,
) -> Result<Vec<PromptRow>> {
    let Some(room) = records::chat(tx, chat)? else {
        return Ok(Vec::new());
    };
    if room.state == ChatState::Ended {
        return Ok(Vec::new());
    }

    match room_end(cause, stopping) {
        RoomEnd::Ended(reason) => {
            let ended_by = match cause {
                Some(EndCause::Holder) => room.ended_by.as_ref(),
                _ => None,
            };
            records::end_chat(tx, chat, ended_by, now, reason)?;
            Ok(Vec::new())
        }
        RoomEnd::Dormant(reason) => Ok(make_dormant(tx, Some(chat), now, reason)?.1),
    }
}

fn make_dormant(
    tx: &Transaction<'_>,
    chat: Option<&str>,
    now: &str,
    cause: &str,
) -> Result<(Recovered, Vec<PromptRow>)> {
    // Match the prompts while their turns still have the Running outcome.
    let withdrawn = select_rows(
        tx,
        "UPDATE chat_prompts SET answer = ?1, answered_at = ?2
         WHERE answer IS NULL AND (?3 IS NULL OR chat = ?3)
           AND turn IN (SELECT id FROM chat_turns WHERE outcome = ?4
                        AND (?3 IS NULL OR chat = ?3))
         RETURNING *",
        params![
            PromptAnswer::Withdrawn.as_str(),
            now,
            chat,
            TurnOutcome::Running.as_str()
        ],
        PromptRow::read,
    )
    .context("withdraw prompts on restart")?;
    let interrupted = select_rows(
        tx,
        "UPDATE chat_turns SET outcome = ?1, ended_at = ?2
         WHERE outcome = ?3 AND (?4 IS NULL OR chat = ?4) RETURNING id",
        params![
            TurnOutcome::InterruptedByRestart.as_str(),
            now,
            TurnOutcome::Running.as_str(),
            chat
        ],
        |row| row.get(0),
    )
    .context("interrupt room turns on restart")?;
    let requeued = requeue_waiting(tx, chat)?;
    let sessions = open_sessions(tx, chat)?;
    clear_sessions(tx, chat, cause)?;
    let recovered = Recovered {
        interrupted,
        withdrawn: withdrawn.iter().map(|prompt| prompt.id.clone()).collect(),
        requeued,
        sessions,
    };
    Ok((recovered, withdrawn))
}

/// Read before [`clear_sessions`] forgets them.
fn open_sessions(tx: &Transaction<'_>, chat: Option<&str>) -> Result<Vec<String>> {
    select_rows(
        tx,
        "SELECT session FROM chats
         WHERE session IS NOT NULL AND state <> ?1 AND (?2 IS NULL OR id = ?2)",
        params![ChatState::Ended.as_str(), chat],
        |row| row.get(0),
    )
    .context("read the sessions of open rooms")
}

/// A chat already without a session keeps the cause that left it so; one that loses a session
/// here, or has turns and no cause yet, takes the new one.
fn clear_sessions(tx: &Transaction<'_>, chat: Option<&str>, cause: &str) -> Result<()> {
    tx.execute(
        "UPDATE chats SET state = ?1, session = NULL,
            end_cause = CASE WHEN session IS NOT NULL OR (end_cause IS NULL AND
                EXISTS(SELECT 1 FROM chat_turns WHERE chat = chats.id))
                THEN ?4 ELSE end_cause END
         WHERE state <> ?2 AND (?3 IS NULL OR id = ?3)",
        params![
            ChatState::Idle.as_str(),
            ChatState::Ended.as_str(),
            chat,
            cause
        ],
    )
    .context("clear room sessions on restart")?;
    Ok(())
}

fn requeue_waiting(tx: &Transaction<'_>, chat: Option<&str>) -> Result<Vec<String>> {
    select_rows(
        tx,
        "UPDATE chat_messages SET state = ?1, bridge_item = NULL, bridge_session = NULL
         WHERE (state = ?2 OR (state = 'delivered' AND turn IS NULL AND bridge_session IS NOT NULL))
           AND (?3 IS NULL OR chat = ?3) RETURNING id",
        params![
            MessageState::Queued.as_str(),
            MessageState::WaitingForClaude.as_str(),
            chat
        ],
        |row| row.get(0),
    )
    .context("requeue messages waiting for Claude on restart")
}
