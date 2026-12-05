use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use super::select_rows;
use crate::plan_server::hosted::identity::PersonId;

record_enum!(ThreadKind {
    Passage => "passage",
    Document => "document",
    ChangeRequest => "change_request",
});

record_enum!(Placement {
    DocumentRemoved => "document_removed",
    PassageRemoved => "passage_removed",
    Anchored => "anchored",
    Document => "document",
});

record_enum!(ThreadState {
    Open => "open",
    Resolved => "resolved",
});

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadRow {
    pub id: String,
    pub feature: String,
    pub doc_key: String,
    pub doc_path: String,
    pub kind: ThreadKind,
    pub placement: Placement,
    pub summary_id: Option<String>,
    pub summary_quote: Option<String>,
    pub state: ThreadState,
    pub resolved_by: Option<PersonId>,
    pub resolved_at: Option<String>,
    pub created_by: PersonId,
    pub created_at: String,
    pub last_activity_at: String,
}

impl ThreadRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            feature: row.get("feature")?,
            doc_key: row.get("doc_key")?,
            doc_path: row.get("doc_path")?,
            kind: row.get("kind")?,
            placement: row.get("placement")?,
            summary_id: row.get("summary_id")?,
            summary_quote: row.get("summary_quote")?,
            state: row.get("state")?,
            resolved_by: row.get::<_, Option<String>>("resolved_by")?.map(PersonId),
            resolved_at: row.get("resolved_at")?,
            created_by: PersonId(row.get("created_by")?),
            created_at: row.get("created_at")?,
            last_activity_at: row.get("last_activity_at")?,
        })
    }
}

pub fn insert_thread(tx: &Transaction<'_>, row: &ThreadRow) -> Result<()> {
    tx.execute(
        "INSERT INTO comment_threads (id, feature, doc_key, doc_path, kind, placement, summary_id,
            summary_quote, state, resolved_by, resolved_at, created_by, created_at, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            row.id,
            row.feature,
            row.doc_key,
            row.doc_path,
            row.kind.as_str(),
            row.placement.as_str(),
            row.summary_id,
            row.summary_quote,
            row.state.as_str(),
            row.resolved_by.as_ref().map(|person| person.0.as_str()),
            row.resolved_at,
            row.created_by.0,
            row.created_at,
            row.last_activity_at,
        ],
    )
    .context("insert comment thread")?;
    Ok(())
}

pub fn thread(conn: &Connection, id: &str) -> Result<Option<ThreadRow>> {
    conn.query_row(
        "SELECT * FROM comment_threads WHERE id = ?1",
        [id],
        ThreadRow::read,
    )
    .optional()
    .context("read comment thread")
}

pub fn threads_of(
    conn: &Connection,
    feature: &str,
    doc_key: Option<&str>,
) -> Result<Vec<ThreadRow>> {
    match doc_key {
        Some(key) => select_rows(
            conn,
            "SELECT * FROM comment_threads WHERE feature = ?1 AND doc_key = ?2
             ORDER BY last_activity_at DESC, id",
            params![feature, key],
            ThreadRow::read,
        ),
        None => select_rows(
            conn,
            "SELECT * FROM comment_threads WHERE feature = ?1 ORDER BY last_activity_at DESC, id",
            [feature],
            ThreadRow::read,
        ),
    }
    .context("list comment threads")
}

pub fn set_state(
    tx: &Transaction<'_>,
    id: &str,
    state: ThreadState,
    by: &PersonId,
    at: &str,
) -> Result<()> {
    let resolved = state == ThreadState::Resolved;
    let changed = tx
        .execute(
            "UPDATE comment_threads SET state = ?2, resolved_by = ?3, resolved_at = ?4
             WHERE id = ?1",
            params![
                id,
                state.as_str(),
                resolved.then_some(&by.0),
                resolved.then_some(at)
            ],
        )
        .context("set comment thread state")?;
    ensure!(changed == 1, "comment thread {id} not found");
    Ok(())
}

pub fn touch(tx: &Transaction<'_>, id: &str, at: &str) -> Result<()> {
    let changed = tx
        .execute(
            "UPDATE comment_threads SET last_activity_at = ?2 WHERE id = ?1",
            params![id, at],
        )
        .context("touch comment thread")?;
    ensure!(changed == 1, "comment thread {id} not found");
    Ok(())
}

pub fn rekey_doc(
    tx: &Transaction<'_>,
    feature: &str,
    old_key: &str,
    new_key: &str,
    new_path: &str,
) -> Result<()> {
    tx.execute(
        "UPDATE comment_threads SET doc_key = ?3, doc_path = ?4 WHERE feature = ?1 AND doc_key = ?2",
        params![feature, old_key, new_key, new_path],
    )
    .context("rekey comment thread documents")?;
    tx.execute(
        "UPDATE thread_anchors SET doc_key = ?3, doc_path = ?4 WHERE feature = ?1 AND doc_key = ?2",
        params![feature, old_key, new_key, new_path],
    )
    .context("rekey thread anchor documents")?;
    Ok(())
}
