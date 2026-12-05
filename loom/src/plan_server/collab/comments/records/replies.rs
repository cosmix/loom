use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, Row, Transaction};

use super::select_rows;
use crate::plan_server::hosted::identity::PersonId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommentRow {
    pub id: String,
    pub thread: String,
    pub feature: String,
    pub author: PersonId,
    pub body: String,
    pub mentions_json: String,
    pub created_at: String,
    pub edited_at: Option<String>,
    pub deleted: bool,
}

impl CommentRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            thread: row.get("thread")?,
            feature: row.get("feature")?,
            author: PersonId(row.get("author")?),
            body: row.get("body")?,
            mentions_json: row.get("mentions_json")?,
            created_at: row.get("created_at")?,
            edited_at: row.get("edited_at")?,
            deleted: row.get("deleted")?,
        })
    }
}

pub fn insert_comment(tx: &Transaction<'_>, row: &CommentRow) -> Result<()> {
    tx.execute(
        "INSERT INTO comments (id, thread, feature, author, body, mentions_json, created_at,
            edited_at, deleted) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            row.id,
            row.thread,
            row.feature,
            row.author.0,
            row.body,
            row.mentions_json,
            row.created_at,
            row.edited_at,
            row.deleted,
        ],
    )
    .context("insert comment")?;
    Ok(())
}

pub fn comments_of(conn: &Connection, thread: &str) -> Result<Vec<CommentRow>> {
    select_rows(
        conn,
        "SELECT * FROM comments WHERE thread = ?1 ORDER BY created_at, id",
        [thread],
        CommentRow::read,
    )
    .context("list thread comments")
}

pub fn edit_comment(
    tx: &Transaction<'_>,
    id: &str,
    body: &str,
    mentions_json: &str,
    at: &str,
) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE comments SET body = ?2, mentions_json = ?3, edited_at = ?4 WHERE id = ?1",
            params![id, body, mentions_json, at],
        )
        .context("edit comment")?;
    ensure!(changed == 1, "comment {id} not found");
    Ok(())
}

pub fn delete_comment(tx: &Transaction<'_>, id: &str) -> Result<()> {
    let changed = tx
        .execute("UPDATE comments SET deleted = 1 WHERE id = ?1", [id])
        .context("mark comment deleted")?;
    ensure!(changed == 1, "comment {id} not found");
    Ok(())
}
