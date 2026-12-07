use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use super::select_rows;
use crate::plan_server::collab::rooms::excerpt::excerpt;
use crate::plan_server::hosted::identity::PersonId;

record_enum!(TurnOutcome {
    Running => "running",
    Finished => "finished",
    Stopped => "stopped",
    InterruptedByRestart => "interrupted_by_restart",
    Failed => "failed",
});

#[derive(Clone, Debug)]
pub struct NewTurn {
    pub id: String,
    pub chat: String,
    pub feature: String,
    pub asker: PersonId,
    pub message: String,
    pub started_at: String,
    pub outcome: TurnOutcome,
    pub items_json: String,
    pub turn_key: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TurnRow {
    pub id: String,
    pub chat: String,
    pub feature: String,
    pub asker: PersonId,
    pub message: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub outcome: TurnOutcome,
    pub stopped_by: Option<PersonId>,
    pub items_json: String,
    pub turn_key: Option<String>,
}

impl TurnRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            chat: row.get("chat")?,
            feature: row.get("feature")?,
            asker: PersonId(row.get("asker")?),
            message: row.get("message")?,
            started_at: row.get("started_at")?,
            ended_at: row.get("ended_at")?,
            outcome: row.get("outcome")?,
            stopped_by: row.get::<_, Option<String>>("stopped_by")?.map(PersonId),
            items_json: row.get("items_json")?,
            turn_key: row.get("turn_key")?,
        })
    }
}

pub fn insert_turn(tx: &Transaction<'_>, turn: &NewTurn) -> Result<()> {
    tx.execute(
        "INSERT INTO chat_turns (id, chat, feature, asker, message, started_at,
            outcome, items_json, turn_key) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            turn.id,
            turn.chat,
            turn.feature,
            turn.asker.0,
            turn.message,
            turn.started_at,
            turn.outcome.as_str(),
            turn.items_json,
            turn.turn_key,
        ],
    )
    .context("insert chat turn")?;
    Ok(())
}

pub fn update_turn(
    tx: &Transaction<'_>,
    id: &str,
    outcome: TurnOutcome,
    ended_at: Option<&str>,
    stopped_by: Option<&PersonId>,
    items_json: &str,
) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE chat_turns SET outcome = ?2, ended_at = ?3, stopped_by = ?4,
                items_json = ?5 WHERE id = ?1",
            params![
                id,
                outcome.as_str(),
                ended_at,
                stopped_by.map(|person| &person.0),
                items_json,
            ],
        )
        .context("update chat turn")?;
    ensure!(changed == 1, "chat turn {id} not found");
    if let Some(ended_at) = ended_at {
        replied(tx, id, ended_at, items_json)?;
    }
    Ok(())
}

/// Store the items of the turn keyed `turn_key`, running or ended: an ended turn still gains
/// the records Claude Code wrote after its Stop. Returns the chat of an ended turn whose items
/// changed, so its room and list are published again.
pub fn set_turn_items(
    tx: &Transaction<'_>,
    turn_key: &str,
    items_json: &str,
) -> Result<Option<String>> {
    let changed: Option<(String, String, Option<String>)> = tx
        .query_row(
            "UPDATE chat_turns SET items_json = ?2 WHERE turn_key = ?1 AND items_json != ?2
             RETURNING id, chat, ended_at",
            params![turn_key, items_json],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .context("update chat turn items")?;
    let Some((id, chat, Some(ended_at))) = changed else {
        return Ok(None);
    };
    replied(tx, &id, &ended_at, items_json)?;
    Ok(Some(chat))
}

/// A turn holding more than the asker's own item is Claude's reply in the transcript, so its
/// end is the chat's latest activity. RFC 3339 times in one offset compare as text. The text of
/// its last `text` item is kept on the chat as the latest reply: a later turn replaces it, and so
/// do late items of the same turn (`<=`), but never an earlier turn's.
fn replied(tx: &Transaction<'_>, id: &str, ended_at: &str, items_json: &str) -> Result<()> {
    if !has_reply(items_json) {
        return Ok(());
    }
    tx.execute(
        "UPDATE chats SET last_message_at = ?2
         WHERE id = (SELECT chat FROM chat_turns WHERE id = ?1)
           AND (last_message_at IS NULL OR last_message_at < ?2)",
        params![id, ended_at],
    )
    .context("update chat's last activity time")?;
    if let Some(excerpt) = reply_excerpt(items_json) {
        tx.execute(
            "UPDATE chats SET last_reply_at = ?2, last_reply_excerpt = ?3
             WHERE id = (SELECT chat FROM chat_turns WHERE id = ?1)
               AND (last_reply_at IS NULL OR last_reply_at <= ?2)",
            params![id, ended_at, excerpt],
        )
        .context("update chat's last reply")?;
    }
    Ok(())
}

/// Whether the turn's items hold something besides the asker's `user` item. Items that do not
/// parse count as a reply, so a malformed record still moves the chat's activity time.
fn has_reply(items_json: &str) -> bool {
    serde_json::from_str::<Vec<serde_json::Value>>(items_json).map_or(true, |items| {
        items
            .iter()
            .any(|item| item.get("type").and_then(|kind| kind.as_str()) != Some("user"))
    })
}

/// The excerpt of the turn's final reply text: its last `text` item, when that has words.
fn reply_excerpt(items_json: &str) -> Option<String> {
    let items: Vec<serde_json::Value> = serde_json::from_str(items_json).ok()?;
    let last = items
        .iter()
        .rfind(|item| item.get("type").and_then(|kind| kind.as_str()) == Some("text"))?;
    let words = excerpt(last.get("markdown")?.as_str()?);
    (!words.is_empty()).then_some(words)
}

pub fn turns(conn: &Connection, chat: &str) -> Result<Vec<TurnRow>> {
    select_rows(
        conn,
        "SELECT * FROM chat_turns WHERE chat = ?1 ORDER BY started_at, id",
        [chat],
        TurnRow::read,
    )
    .context("list chat turns")
}

#[cfg(test)]
pub fn running_turns(conn: &Connection) -> Result<Vec<TurnRow>> {
    select_rows(
        conn,
        "SELECT * FROM chat_turns WHERE outcome = ?1 ORDER BY started_at, id",
        [TurnOutcome::Running.as_str()],
        TurnRow::read,
    )
    .context("list running chat turns")
}
