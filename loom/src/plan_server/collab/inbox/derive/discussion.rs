use anyhow::{Context, Result};
use rusqlite::{Connection, Row};

use super::read_item;
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place};

pub(super) const COMMENT_MENTIONS: &str =
    "SELECT t.feature, t.doc_path, c.thread, c.author AS actor, c.body AS excerpt,
                COALESCE(c.edited_at, c.created_at) AS at
         FROM comment_mentions x
         JOIN comments c ON c.id = x.comment
         JOIN comment_threads t ON t.id = c.thread
         WHERE x.person = ?1 AND c.deleted = 0 AND c.author <> ?1
         ORDER BY c.rowid DESC";

pub(super) const REPLIES: &str = "WITH participating AS (
             SELECT id, feature, doc_path, NULL AS first_comment
             FROM comment_threads WHERE created_by = ?1
             UNION ALL
             SELECT t.id, t.feature, t.doc_path, MIN(c.rowid)
             FROM comments c JOIN comment_threads t ON t.id = c.thread
             WHERE c.author = ?1 AND t.created_by <> ?1 GROUP BY t.id
         )
         SELECT t.feature, t.doc_path, c.thread, c.author AS actor, c.body AS excerpt,
                c.created_at AS at
         FROM participating t JOIN comments c ON c.thread = t.id
         WHERE c.deleted = 0 AND c.author <> ?1
           AND (t.first_comment IS NULL OR c.rowid > t.first_comment)
         ORDER BY c.rowid DESC";

pub(super) const DECISIONS: &str =
    "SELECT t.feature, t.doc_path, s.thread, s.answered_by AS actor, s.answered_at AS at,
                CASE s.state WHEN 'accepted' THEN 'Suggestion accepted'
                    ELSE 'Suggestion rejected' END AS excerpt
         FROM suggestions s
         JOIN comments c ON c.id = s.comment
         JOIN comment_threads t ON t.id = s.thread
         WHERE c.author = ?1 AND c.deleted = 0 AND s.answered_by <> ?1
           AND s.answered_at IS NOT NULL AND s.state IN ('accepted', 'rejected')
         ORDER BY s.rowid DESC";

pub(super) fn comment_mentions(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(conn, COMMENT_MENTIONS, [&person.0], |row| {
        thread_item(row, ItemKind::Mention)
    })
    .context("derive comment mentions")
}

pub(super) fn replies(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    // A reply reaches participants already in the thread when the reply was posted.
    select_rows(conn, REPLIES, [&person.0], |row| {
        thread_item(row, ItemKind::Reply)
    })
    .context("derive comment replies")
}

pub(super) fn decisions(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(conn, DECISIONS, [&person.0], |row| {
        thread_item(row, ItemKind::Reply)
    })
    .context("derive suggestion decisions")
}

fn thread_item(row: &Row<'_>, kind: ItemKind) -> rusqlite::Result<InboxItem> {
    let thread: String = row.get("thread")?;
    let place = Place::Thread {
        doc_path: row.get("doc_path")?,
        thread: thread.clone(),
    };
    // Chat and thread mentions share a kind, so prefix their place identifiers.
    read_item(row, kind, place, &format!("thread:{thread}"))
}
