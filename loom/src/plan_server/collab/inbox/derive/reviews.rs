use anyhow::{Context, Result};
use rusqlite::{params, Connection, Row};

use super::read_item;
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place, WaitState};

pub(super) fn requests(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(
        conn,
        "SELECT r.id, r.feature, r.doc_path, r.requested_by AS actor, r.requested_at AS at,
                COALESCE(r.note, 'Review requested') AS excerpt, r.withdrawn_at,
                EXISTS (SELECT 1 FROM review_answers a WHERE a.feature = r.feature
                    AND a.reviewer = r.reviewer AND a.request = r.id) AS answered
         FROM review_requests r
         WHERE r.reviewer = ?1 AND r.requested_by <> ?1
         ORDER BY r.rowid DESC",
        [&person.0],
        |row| {
            let key: String = row.get("id")?;
            let mut item = read_item(row, ItemKind::ReviewRequest, panel(row)?, &key)?;
            item.waiting = Some(if row.get("answered")? {
                WaitState::Answered
            } else if row.get::<_, Option<String>>("withdrawn_at")?.is_some() {
                WaitState::Withdrawn
            } else {
                WaitState::Waiting
            });
            Ok(item)
        },
    )
    .context("derive personal review requests")
}

pub(super) fn requested_answers(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(
        conn,
        "SELECT a.feature, a.doc_path, a.doc_key, a.reviewer AS actor, a.answered_at AS at,
                COALESCE(a.note, CASE a.verdict WHEN 'approve' THEN 'Approved'
                    ELSE 'Changes requested' END) AS excerpt
         FROM review_requests r JOIN review_answers a
             ON a.feature = r.feature AND a.reviewer = r.reviewer AND a.request = r.id
         WHERE r.requested_by = ?1 AND a.reviewer <> ?1
         ORDER BY a.rowid DESC",
        [&person.0],
        |row| answer_item(row, ItemKind::ReviewAnswer),
    )
    .context("derive answers to personal review requests")
}

pub(super) fn unrequested_answers(
    conn: &Connection,
    person: &PersonId,
    is_superowner: bool,
) -> Result<Vec<InboxItem>> {
    select_rows(
        conn,
        "WITH eligible AS (
             SELECT a.rowid AS answer_order, feature, doc_path, doc_key, reviewer,
                    answered_at, note, verdict FROM review_answers a
             WHERE a.request IS NULL AND a.reviewer <> ?1 AND a.feature IN (
                 SELECT feature FROM role_grants WHERE person_id = ?1 AND role = 'owner'
             )
             UNION ALL
             SELECT a.rowid AS answer_order, feature, doc_path, doc_key, reviewer,
                    answered_at, note, verdict FROM review_answers a
             WHERE ?2 AND a.request IS NULL AND a.reviewer <> ?1 AND NOT EXISTS (
                 SELECT 1 FROM role_grants g WHERE g.feature = a.feature AND g.role = 'owner'
             )
         )
         SELECT feature, doc_path, doc_key, reviewer AS actor, answered_at AS at,
                COALESCE(note, CASE verdict WHEN 'approve' THEN 'Approved'
                    ELSE 'Changes requested' END) AS excerpt
         FROM eligible ORDER BY answer_order DESC",
        params![person.0, is_superowner],
        |row| answer_item(row, ItemKind::UnrequestedAnswer),
    )
    .context("derive unrequested answers for feature owners")
}

fn panel(row: &Row<'_>) -> rusqlite::Result<Place> {
    Ok(Place::ReviewPanel {
        doc_path: row.get("doc_path")?,
    })
}

fn answer_item(row: &Row<'_>, kind: ItemKind) -> rusqlite::Result<InboxItem> {
    let doc_key: String = row.get("doc_key")?;
    read_item(row, kind, panel(row)?, &doc_key)
}
