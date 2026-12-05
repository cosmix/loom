use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use crate::plan_server::hosted::identity::PersonId;

record_enum!(SuggestionState {
    Pending => "pending",
    Accepting => "accepting",
    Accepted => "accepted",
    Rejected => "rejected",
});

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SuggestionRow {
    pub id: String,
    pub comment: String,
    pub thread: String,
    pub feature: String,
    pub against_text: String,
    pub replacement: String,
    pub state: SuggestionState,
    pub answered_by: Option<PersonId>,
    pub answered_at: Option<String>,
    pub version: Option<String>,
}

impl SuggestionRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            comment: row.get("comment")?,
            thread: row.get("thread")?,
            feature: row.get("feature")?,
            against_text: row.get("against_text")?,
            replacement: row.get("replacement")?,
            state: row.get("state")?,
            answered_by: row.get::<_, Option<String>>("answered_by")?.map(PersonId),
            answered_at: row.get("answered_at")?,
            version: row.get("version")?,
        })
    }
}

pub fn insert_suggestion(tx: &Transaction<'_>, row: &SuggestionRow) -> Result<()> {
    tx.execute(
        "INSERT INTO suggestions (id, comment, thread, feature, against_text, replacement, state,
            answered_by, answered_at, version) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            row.id,
            row.comment,
            row.thread,
            row.feature,
            row.against_text,
            row.replacement,
            row.state.as_str(),
            row.answered_by.as_ref().map(|person| person.0.as_str()),
            row.answered_at,
            row.version,
        ],
    )
    .context("insert suggestion")?;
    Ok(())
}

pub fn suggestion(conn: &Connection, id: &str) -> Result<Option<SuggestionRow>> {
    conn.query_row(
        "SELECT * FROM suggestions WHERE id = ?1",
        [id],
        SuggestionRow::read,
    )
    .optional()
    .context("read suggestion")
}

pub fn answer_suggestion(
    tx: &Transaction<'_>,
    id: &str,
    from: SuggestionState,
    to: SuggestionState,
    answered_by: Option<&PersonId>,
    answered_at: Option<&str>,
    version: Option<&str>,
) -> Result<bool> {
    let changed = tx
        .execute(
            "UPDATE suggestions SET state = ?3, answered_by = ?4, answered_at = ?5, version = ?6
             WHERE id = ?1 AND state = ?2",
            params![
                id,
                from.as_str(),
                to.as_str(),
                answered_by.map(|person| person.0.as_str()),
                answered_at,
                version,
            ],
        )
        .context("answer suggestion")?;
    Ok(changed == 1)
}
