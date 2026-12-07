use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use uuid::Uuid;

use super::select_rows;
use crate::plan_server::hosted::identity::PersonId;

record_enum!(MessageState {
    Posted => "posted",
    Queued => "queued",
    WaitingForClaude => "waiting_for_claude",
    Delivered => "delivered",
    Withdrawn => "withdrawn",
    Returned => "returned",
});

#[derive(Clone, Debug)]
pub struct NewMessage {
    pub chat: String,
    pub feature: String,
    pub author: PersonId,
    pub client_id: String,
    pub text: String,
    pub attachments_json: String,
    pub to_claude: bool,
    pub mentions_json: String,
    pub note: Option<String>,
    pub state: MessageState,
    pub at: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageRow {
    pub id: String,
    pub chat: String,
    pub feature: String,
    pub seq: i64,
    pub author: PersonId,
    pub client_id: String,
    pub text: String,
    pub attachments_json: String,
    pub to_claude: bool,
    pub mentions_json: String,
    pub note: Option<String>,
    pub state: MessageState,
    pub turn: Option<String>,
    pub at: String,
    pub bridge_item: Option<String>,
    pub bridge_session: Option<String>,
    /// The page the author was reading, offered to Claude with the message. Whether it is
    /// delivered is `viewed::Carried`'s call: a session is given an unchanged page once.
    pub viewed_json: Option<String>,
}

impl MessageRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            chat: row.get("chat")?,
            feature: row.get("feature")?,
            seq: row.get("seq")?,
            author: PersonId(row.get("author")?),
            client_id: row.get("client_id")?,
            text: row.get("text")?,
            attachments_json: row.get("attachments_json")?,
            to_claude: row.get("to_claude")?,
            mentions_json: row.get("mentions_json")?,
            note: row.get("note")?,
            state: row.get("state")?,
            turn: row.get("turn")?,
            at: row.get("at")?,
            bridge_item: row.get("bridge_item")?,
            bridge_session: row.get("bridge_session")?,
            viewed_json: row.get("viewed_json")?,
        })
    }
}

pub fn insert_message(tx: &Transaction<'_>, message: &NewMessage) -> Result<MessageRow> {
    // Allocate the sequence in the INSERT so it sees all earlier writes in this transaction.
    let inserted = tx
        .query_row(
            "INSERT INTO chat_messages (id, chat, feature, seq, author, client_id, text,
                attachments_json, to_claude, mentions_json, note, state, at)
             SELECT ?1, ?2, ?3, (SELECT COALESCE(MAX(seq), 0) + 1 FROM chat_messages WHERE chat = ?2),
                ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12
             FROM chats WHERE id = ?2 AND feature = ?3
             ON CONFLICT (chat, author, client_id) DO NOTHING RETURNING *",
            params![
                Uuid::new_v4().to_string(),
                message.chat,
                message.feature,
                message.author.0,
                message.client_id,
                message.text,
                message.attachments_json,
                message.to_claude,
                message.mentions_json,
                message.note,
                message.state.as_str(),
                message.at,
            ],
            MessageRow::read,
        )
        .optional()
        .context("insert chat message")?;
    if let Some(row) = inserted {
        tx.execute(
            "UPDATE chats SET last_message_at = ?2 WHERE id = ?1",
            params![row.chat, row.at],
        )
        .context("update chat's last message time")?;
        return Ok(row);
    }
    existing_message(tx, message)
}

/// The row an earlier post with the same client id stored, refused when the
/// chat is not in the message's feature.
fn existing_message(tx: &Transaction<'_>, message: &NewMessage) -> Result<MessageRow> {
    tx.query_row(
        "SELECT * FROM chat_messages
         WHERE chat = ?1 AND author = ?2 AND client_id = ?3 AND feature = ?4",
        params![
            message.chat,
            message.author.0,
            message.client_id,
            message.feature
        ],
        MessageRow::read,
    )
    .optional()
    .context("read existing chat message")?
    .with_context(|| {
        format!(
            "chat {} not found in feature {}",
            message.chat, message.feature
        )
    })
}

pub fn set_message_state(
    tx: &Transaction<'_>,
    chat: &str,
    id: &str,
    state: MessageState,
) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE chat_messages SET state = ?3 WHERE chat = ?1 AND id = ?2",
            params![chat, id, state.as_str()],
        )
        .context("set chat message state")?;
    ensure!(changed == 1, "message {id} not found in chat {chat}");
    Ok(())
}

pub fn set_message_viewed(tx: &Transaction<'_>, id: &str, viewed_json: &str) -> Result<()> {
    tx.execute(
        "UPDATE chat_messages SET viewed_json = ?2 WHERE id = ?1",
        params![id, viewed_json],
    )
    .context("store the message's viewed page")?;
    Ok(())
}

pub fn messages(conn: &Connection, chat: &str) -> Result<Vec<MessageRow>> {
    select_rows(
        conn,
        "SELECT * FROM chat_messages WHERE chat = ?1 ORDER BY seq",
        [chat],
        MessageRow::read,
    )
    .context("list chat messages")
}

/// The latest message the chat's people can read as said: posted to people, or delivered to
/// Claude and in a turn. Queued, waiting, withdrawn and returned messages are not.
pub fn last_counted_message(conn: &Connection, chat: &str) -> Result<Option<MessageRow>> {
    conn.query_row(
        "SELECT * FROM chat_messages WHERE chat = ?1 AND state IN (?2, ?3)
         AND NOT (turn IS NULL AND bridge_session IS NOT NULL) ORDER BY seq DESC LIMIT 1",
        params![
            chat,
            MessageState::Posted.as_str(),
            MessageState::Delivered.as_str()
        ],
        MessageRow::read,
    )
    .optional()
    .context("read chat's last message")
}

pub fn queued(conn: &Connection, chat: &str) -> Result<Vec<MessageRow>> {
    select_rows(
        conn,
        "SELECT * FROM chat_messages WHERE chat = ?1 AND (state IN (?2, ?3)
         OR (state='delivered' AND turn IS NULL AND bridge_session IS NOT NULL)) ORDER BY seq",
        params![
            chat,
            MessageState::Queued.as_str(),
            MessageState::WaitingForClaude.as_str()
        ],
        MessageRow::read,
    )
    .context("list queued chat messages")
}
