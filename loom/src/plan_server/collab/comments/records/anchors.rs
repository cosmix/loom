use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, Row, Transaction};

use super::select_rows;

record_enum!(AnchorPlacement {
    Anchored => "anchored",
    PassageRemoved => "passage_removed",
    DocumentRemoved => "document_removed",
});

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnchorRow {
    pub id: String,
    pub thread: String,
    pub feature: String,
    pub ord: i64,
    pub doc_key: String,
    pub doc_path: String,
    pub quote: String,
    pub anchor_start: usize,
    pub anchor_end: usize,
    pub anchor_version: Option<String>,
    pub placement: AnchorPlacement,
}

impl AnchorRow {
    pub(in crate::plan_server::collab::comments) fn following(
        conn: &Connection,
        path: &str,
    ) -> Result<Vec<Self>> {
        select_rows(
            conn,
            "SELECT a.* FROM thread_anchors a JOIN comment_threads t ON t.id = a.thread
            WHERE a.doc_path = ?1 AND a.placement = ?2 AND t.state = ?3",
            [
                path,
                AnchorPlacement::Anchored.as_str(),
                super::ThreadState::Open.as_str(),
            ],
            Self::read,
        )
        .context("read anchors for live document")
    }

    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            thread: row.get("thread")?,
            feature: row.get("feature")?,
            ord: row.get("ord")?,
            doc_key: row.get("doc_key")?,
            doc_path: row.get("doc_path")?,
            quote: row.get("quote")?,
            anchor_start: read_offset(row, "anchor_start")?,
            anchor_end: read_offset(row, "anchor_end")?,
            anchor_version: row.get("anchor_version")?,
            placement: row.get("placement")?,
        })
    }
}

fn read_offset(row: &Row<'_>, column: &str) -> rusqlite::Result<usize> {
    let index = row.as_ref().column_index(column)?;
    let value = row.get::<_, i64>(index)?;
    usize::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, value))
}

pub fn insert_anchor(tx: &Transaction<'_>, row: &AnchorRow) -> Result<()> {
    let start = i64::try_from(row.anchor_start).context("store anchor start offset")?;
    let end = i64::try_from(row.anchor_end).context("store anchor end offset")?;
    tx.execute(
        "INSERT INTO thread_anchors (id, thread, feature, ord, doc_key, doc_path, quote,
            anchor_start, anchor_end, anchor_version, placement)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            row.id,
            row.thread,
            row.feature,
            row.ord,
            row.doc_key,
            row.doc_path,
            row.quote,
            start,
            end,
            row.anchor_version,
            row.placement.as_str(),
        ],
    )
    .context("insert thread anchor")?;
    Ok(())
}

pub fn anchors_of(conn: &Connection, thread: &str) -> Result<Vec<AnchorRow>> {
    select_rows(
        conn,
        "SELECT * FROM thread_anchors WHERE thread = ?1 ORDER BY ord",
        [thread],
        AnchorRow::read,
    )
    .context("list thread anchors")
}

/// Anchors of several threads, each thread's in `ord` order, in one query.
pub fn anchors_of_threads(conn: &Connection, threads: &[&str]) -> Result<Vec<AnchorRow>> {
    select_rows(
        conn,
        "SELECT * FROM thread_anchors WHERE thread IN (SELECT value FROM json_each(?1))
         ORDER BY thread, ord",
        [serde_json::to_string(threads).context("encode thread ids")?],
        AnchorRow::read,
    )
    .context("list anchors of threads")
}

pub fn set_anchor(
    tx: &Transaction<'_>,
    anchor_id: &str,
    start: usize,
    end: usize,
    version: Option<&str>,
    placement: AnchorPlacement,
) -> Result<()> {
    let start = i64::try_from(start).context("store anchor start offset")?;
    let end = i64::try_from(end).context("store anchor end offset")?;
    let changed = tx
        .execute(
            "UPDATE thread_anchors SET anchor_start = ?2, anchor_end = ?3, anchor_version = ?4,
                placement = ?5 WHERE id = ?1",
            params![anchor_id, start, end, version, placement.as_str()],
        )
        .context("set thread anchor")?;
    ensure!(changed == 1, "thread anchor {anchor_id} not found");
    Ok(())
}
