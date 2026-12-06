use anyhow::{Context, Result};
use rusqlite::{params, Connection, Transaction};
use std::collections::BTreeSet;
use std::path::Path;

use super::AnchorRow;
use crate::plan_server::collab::comments::{
    anchor::Placement,
    records::{self, AnchorPlacement},
    threads::Deletion,
};
use crate::plan_server::collab::{doc_key::doc_key, reviews, sql::select_rows};
use crate::planning::kinds::{feature_dir_name, root_of};

pub(super) struct Passage {
    pub row: AnchorRow,
    pub version: Option<String>,
}

pub(super) fn anchored_documents(conn: &Connection) -> Result<Vec<String>> {
    select_rows(
        conn,
        "SELECT DISTINCT a.doc_path FROM thread_anchors a
        JOIN comment_threads t ON t.id = a.thread WHERE a.placement = ?1 AND t.state = ?2",
        [
            AnchorPlacement::Anchored.as_str(),
            records::ThreadState::Open.as_str(),
        ],
        |r| r.get(0),
    )
    .context("list documents with stored comment anchors")
}

pub(super) fn passages(conn: &Connection, path: &str) -> Result<Vec<Passage>> {
    Ok(records::AnchorRow::following(conn, path)?
        .into_iter()
        .map(|r| Passage {
            row: AnchorRow {
                anchor: r.id,
                thread: r.thread,
                start: r.anchor_start,
                end: r.anchor_end,
            },
            version: r.anchor_version,
        })
        .collect())
}

pub(super) fn save(tx: &Transaction<'_>, row: &AnchorRow, placement: &Placement) -> Result<bool> {
    let (start, end, status) = match *placement {
        Placement::Anchored { start, end } => (start, end, AnchorPlacement::Anchored),
        Placement::PassageRemoved => (row.start, row.end, AnchorPlacement::PassageRemoved),
    };
    // A reply deletion or resolve can commit while version text is being read.
    let applicable: bool = tx
        .query_row(
            "SELECT EXISTS (
        SELECT 1 FROM thread_anchors a JOIN comment_threads t ON t.id = a.thread
        WHERE a.id = ?1 AND a.anchor_start = ?2 AND a.anchor_end = ?3
          AND a.placement = ?4 AND t.state = ?5)",
            params![
                row.anchor,
                i64::try_from(row.start)?,
                i64::try_from(row.end)?,
                AnchorPlacement::Anchored.as_str(),
                records::ThreadState::Open.as_str(),
            ],
            |r| r.get(0),
        )
        .context("check anchor before applying edits")?;
    if applicable {
        records::set_anchor(tx, &row.anchor, start, end, None, status)?;
    }
    Ok(applicable)
}

pub(super) fn refresh(tx: &Transaction<'_>, threads: &BTreeSet<String>) -> Result<()> {
    for thread in threads {
        tx.execute("UPDATE comment_threads SET placement = CASE
            WHEN EXISTS (SELECT 1 FROM thread_anchors WHERE thread = ?1 AND placement = 'anchored')
                THEN 'anchored'
            WHEN EXISTS (SELECT 1 FROM thread_anchors WHERE thread = ?1 AND placement = 'passage_removed')
                THEN 'passage_removed'
            ELSE 'document_removed' END WHERE id = ?1
            AND EXISTS (SELECT 1 FROM thread_anchors WHERE thread = ?1)", [thread])
            .context("refresh thread placement")?;
    }
    Ok(())
}

pub(super) fn threads_at(conn: &Connection, path: &str) -> Result<BTreeSet<String>> {
    let ids = select_rows(
        conn,
        "SELECT id FROM comment_threads WHERE doc_path = ?1
        UNION SELECT thread FROM thread_anchors WHERE doc_path = ?1",
        [path],
        |r| r.get(0),
    )?;
    Ok(ids.into_iter().collect())
}

/// The watcher delivers Removed before Moved. Keep just the placements that remove changed.
#[derive(Default)]
pub(super) struct Removed {
    anchors: Vec<(String, String)>,
    documents: Vec<String>,
}

pub(super) fn remove(tx: &Transaction<'_>, path: &str) -> Result<(Removed, BTreeSet<String>)> {
    let threads = threads_at(tx, path)?;
    let anchors = select_rows(
        tx,
        "SELECT id, placement FROM thread_anchors
        WHERE doc_path = ?1 AND placement <> 'document_removed'",
        [path],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let documents = select_rows(
        tx,
        "SELECT id FROM comment_threads WHERE doc_path = ?1
        AND placement = 'document'",
        [path],
        |r| r.get(0),
    )?;
    tx.execute(
        "UPDATE thread_anchors SET placement = 'document_removed' WHERE doc_path = ?1",
        [path],
    )
    .context("mark removed document anchors")?;
    tx.execute(
        "UPDATE comment_threads SET placement = 'document_removed'
        WHERE doc_path = ?1 AND placement = 'document'",
        [path],
    )
    .context("mark removed document threads")?;
    refresh(tx, &threads)?;
    Ok((Removed { anchors, documents }, threads))
}

fn restore(tx: &Transaction<'_>, from: &str, previous: Option<&Removed>) -> Result<()> {
    if let Some(previous) = previous {
        for (id, placement) in &previous.anchors {
            tx.execute(
                "UPDATE thread_anchors SET placement = ?2 WHERE id = ?1 AND doc_path = ?3",
                params![id, placement, from],
            )
            .context("restore renamed anchor placement")?;
        }
        for id in &previous.documents {
            tx.execute(
                "UPDATE comment_threads SET placement = 'document' WHERE id = ?1 AND doc_path = ?2",
                params![id, from],
            )
            .context("restore renamed document thread")?;
        }
    }
    Ok(())
}

pub(super) struct Renamed {
    pub threads: BTreeSet<String>,
    pub gone: Vec<Deletion>,
}

/// The feature directory a stored repo-relative document path lies in; its own first component
/// is the docs root it was stored under.
fn feature_of(path: &str) -> &str {
    let path = Path::new(path);
    root_of(path)
        .and_then(|root| feature_dir_name(path, &root))
        .unwrap_or_default()
}

pub(super) fn rename(
    tx: &Transaction<'_>,
    from: &str,
    to: &str,
    previous: Option<&Removed>,
) -> Result<Renamed> {
    let threads = threads_at(tx, from)?;
    let new = feature_of(to);
    restore(tx, from, previous)?;
    let gone = select_rows(
        tx,
        "SELECT id, feature FROM comment_threads WHERE doc_path = ?1 AND feature <> ?2",
        [from, new],
        |r| {
            Ok(Deletion {
                thread: r.get(0)?,
                feature: r.get(1)?,
                gone: true,
            })
        },
    )?;
    for table in ["thread_anchors", "comments", "suggestions"] {
        let sql = format!(
            "UPDATE {table} SET feature = ?2 WHERE thread IN
             (SELECT id FROM comment_threads WHERE doc_path = ?1 AND feature <> ?2)"
        );
        tx.execute(&sql, [from, new])?;
    }
    tx.execute(
        "UPDATE comment_threads SET doc_path = ?2, feature = ?3 WHERE doc_path = ?1",
        [from, to, new],
    )?;
    tx.execute(
        "UPDATE thread_anchors SET doc_path = ?2 WHERE doc_path = ?1",
        [from, to],
    )?;
    rename_history(tx, from, to, new)?;
    refresh(tx, &threads)?;
    Ok(Renamed { threads, gone })
}

fn rename_history(tx: &Transaction<'_>, from: &str, to: &str, new_feature: &str) -> Result<()> {
    let key = doc_key(Path::new(from));
    let old = feature_of(from);
    // Earlier moves could update the path while leaving the stored feature behind.
    let features: Vec<String> = select_rows(
        tx,
        "SELECT ?2 UNION SELECT feature FROM review_requests WHERE doc_path = ?1
         UNION SELECT feature FROM review_answers WHERE doc_path = ?1
         UNION SELECT feature FROM settle_snapshots WHERE doc_path = ?1",
        [from, old],
        |r| r.get(0),
    )?;
    for old in features {
        reviews::records::rename_doc(tx, &old, &key, to)?;
    }
    tx.execute(
        "UPDATE last_seen SET doc_path = ?3, feature = ?4 WHERE doc_key = ?2
         AND (doc_path = ?1 OR feature = ?5)",
        [from, &key, to, new_feature, old],
    )?;
    Ok(())
}

pub(super) fn pin(tx: &Transaction<'_>, path: &str, version: &str, rows: &[Passage]) -> Result<()> {
    for p in rows.iter().filter(|p| p.version.is_none()) {
        tx.execute(
            "UPDATE thread_anchors SET anchor_version = ?2 WHERE doc_path = ?1
            AND id = ?3 AND anchor_start = ?4 AND anchor_end = ?5 AND anchor_version IS NULL
            AND placement = ?6 AND thread IN (SELECT id FROM comment_threads WHERE state = ?7)",
            params![
                path,
                version,
                p.row.anchor,
                i64::try_from(p.row.start)?,
                i64::try_from(p.row.end)?,
                AnchorPlacement::Anchored.as_str(),
                records::ThreadState::Open.as_str()
            ],
        )
        .context("pin comment anchor to written version")?;
    }
    Ok(())
}
