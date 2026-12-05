use anyhow::{Context, Result};
use rusqlite::{params, Row, Transaction};

use super::select_rows;
use crate::plan_server::hosted::identity::PersonId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnedRow {
    pub chat: String,
    pub feature: String,
    pub person: PersonId,
    pub message: String,
    pub text: String,
    pub at: String,
}

impl ReturnedRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            chat: row.get("chat")?,
            feature: row.get("feature")?,
            person: PersonId(row.get("person")?),
            message: row.get("message")?,
            text: row.get("text")?,
            at: row.get("at")?,
        })
    }
}

pub fn insert_returned(tx: &Transaction<'_>, returned: &ReturnedRow) -> Result<()> {
    tx.execute(
        "INSERT INTO chat_returned (chat, feature, person, message, text, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            returned.chat,
            returned.feature,
            returned.person.0,
            returned.message,
            returned.text,
            returned.at,
        ],
    )
    .context("insert returned chat text")?;
    Ok(())
}

pub fn take_returned(
    tx: &Transaction<'_>,
    chat: &str,
    person: &PersonId,
) -> Result<Vec<ReturnedRow>> {
    let rows = select_rows(
        tx,
        "SELECT * FROM chat_returned WHERE chat = ?1 AND person = ?2 ORDER BY at, message",
        params![chat, person.0],
        ReturnedRow::read,
    )
    .context("read returned chat texts")?;
    tx.execute(
        "DELETE FROM chat_returned WHERE chat = ?1 AND person = ?2",
        params![chat, person.0],
    )
    .context("delete taken chat texts")?;
    Ok(rows)
}
