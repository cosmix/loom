use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use super::select_rows;
use crate::plan_server::hosted::identity::PersonId;

record_enum!(ChatState {
    Starting => "starting",
    Idle => "idle",
    Working => "working",
    NeedsAnswer => "needs_answer",
    WrappingUp => "wrapping_up",
    Ended => "ended",
    Stopped => "stopped",
});

#[derive(Clone, Debug)]
pub struct NewChat {
    pub id: String,
    pub feature: String,
    pub plan: Option<String>,
    pub name: String,
    pub offer: Option<String>,
    pub started_by: PersonId,
    pub started_at: String,
    pub start_client_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChatRecord {
    pub id: String,
    pub feature: String,
    pub plan: Option<String>,
    pub name: String,
    pub offer: Option<String>,
    pub started_by: PersonId,
    pub started_at: String,
    pub state: ChatState,
    pub session: Option<String>,
    pub ended_by: Option<PersonId>,
    pub ended_at: Option<String>,
    pub end_cause: Option<String>,
    pub last_message_at: Option<String>,
    /// When the latest reply with text ended, and its excerpt: see `turns::replied`.
    pub last_reply_at: Option<String>,
    pub last_reply_excerpt: Option<String>,
    pub start_client_id: Option<String>,
}

impl ChatRecord {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            feature: row.get("feature")?,
            plan: row.get("plan")?,
            name: row.get("name")?,
            offer: row.get("offer")?,
            started_by: PersonId(row.get("started_by")?),
            started_at: row.get("started_at")?,
            state: row.get("state")?,
            session: row.get("session")?,
            ended_by: row.get::<_, Option<String>>("ended_by")?.map(PersonId),
            ended_at: row.get("ended_at")?,
            end_cause: row.get("end_cause")?,
            last_message_at: row.get("last_message_at")?,
            last_reply_at: row.get("last_reply_at")?,
            last_reply_excerpt: row.get("last_reply_excerpt")?,
            start_client_id: row.get("start_client_id")?,
        })
    }
}

pub fn insert_chat(tx: &Transaction<'_>, chat: &NewChat) -> Result<String> {
    let inserted = tx
        .query_row(
            "INSERT INTO chats (id, feature, plan, name, offer, started_by, started_at,
                state, start_client_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (feature, started_by, start_client_id) DO NOTHING RETURNING id",
            params![
                chat.id,
                chat.feature,
                chat.plan,
                chat.name,
                chat.offer,
                chat.started_by.0,
                chat.started_at,
                ChatState::Starting.as_str(),
                chat.start_client_id,
            ],
            |row| row.get(0),
        )
        .optional()
        .context("insert chat")?;
    if let Some(id) = inserted {
        return Ok(id);
    }
    tx.query_row(
        "SELECT id FROM chats WHERE feature = ?1 AND started_by = ?2 AND start_client_id = ?3",
        params![chat.feature, chat.started_by.0, chat.start_client_id],
        |row| row.get(0),
    )
    .context("read existing chat after repeated start")
}

pub fn chat(conn: &Connection, id: &str) -> Result<Option<ChatRecord>> {
    conn.query_row("SELECT * FROM chats WHERE id = ?1", [id], ChatRecord::read)
        .optional()
        .context("read chat")
}

pub fn chats_of(conn: &Connection, feature: &str) -> Result<Vec<ChatRecord>> {
    select_rows(
        conn,
        "SELECT * FROM chats WHERE feature = ?1
         ORDER BY (state = ?2), started_at DESC, id",
        params![feature, ChatState::Ended.as_str()],
        ChatRecord::read,
    )
    .context("list feature chats")
}

pub fn set_chat_state(tx: &Transaction<'_>, id: &str, state: ChatState) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE chats SET state = ?2 WHERE id = ?1",
            params![id, state.as_str()],
        )
        .context("set chat state")?;
    ensure!(changed == 1, "chat {id} not found");
    Ok(())
}

pub fn set_chat_session(tx: &Transaction<'_>, id: &str, session: Option<&str>) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE chats SET session = ?2 WHERE id = ?1",
            params![id, session],
        )
        .context("set chat session")?;
    ensure!(changed == 1, "chat {id} not found");
    Ok(())
}

pub fn end_chat(
    tx: &Transaction<'_>,
    id: &str,
    ended_by: Option<&PersonId>,
    ended_at: &str,
    cause: &str,
) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE chats SET state = ?2, session = NULL, ended_by = ?3, ended_at = ?4,
                end_cause = ?5 WHERE id = ?1",
            params![
                id,
                ChatState::Ended.as_str(),
                ended_by.map(|person| &person.0),
                ended_at,
                cause,
            ],
        )
        .context("end chat")?;
    ensure!(changed == 1, "chat {id} not found");
    Ok(())
}
