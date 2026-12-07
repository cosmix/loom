use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, Row, Transaction};

use super::select_rows;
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
    // A turn holding more than the asker's own item is Claude's reply in the transcript, so its
    // end is the chat's latest activity. RFC 3339 times in one offset compare as text.
    if let Some(ended_at) = ended_at.filter(|_| has_reply(items_json)) {
        tx.execute(
            "UPDATE chats SET last_message_at = ?2
             WHERE id = (SELECT chat FROM chat_turns WHERE id = ?1)
               AND (last_message_at IS NULL OR last_message_at < ?2)",
            params![id, ended_at],
        )
        .context("update chat's last activity time")?;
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
