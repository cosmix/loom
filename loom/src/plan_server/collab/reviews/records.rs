//! SQLite records for review requests, answers and settle snapshots.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::super::sql::select_rows;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{FeatureTable, SchemaPart};

pub const SCHEMA: SchemaPart = SchemaPart {
    name: "reviews",
    sql: "CREATE TABLE review_requests (id TEXT PRIMARY KEY, feature TEXT NOT NULL,
            doc_key TEXT NOT NULL, doc_path TEXT NOT NULL, reviewer TEXT NOT NULL,
            requested_by TEXT NOT NULL, note TEXT, requested_at TEXT NOT NULL, withdrawn_at TEXT,
            withdrawn_by TEXT, withdrawn_reason TEXT);
        CREATE TABLE review_answers (id TEXT PRIMARY KEY, feature TEXT NOT NULL,
            doc_key TEXT NOT NULL, doc_path TEXT NOT NULL, reviewer TEXT NOT NULL, request TEXT,
            verdict TEXT NOT NULL, note TEXT, thread TEXT, version TEXT NOT NULL,
            answered_at TEXT NOT NULL, versions_json TEXT NOT NULL, client_id TEXT,
            UNIQUE (reviewer, client_id));
        CREATE TABLE settle_snapshots (version TEXT PRIMARY KEY, feature TEXT NOT NULL,
            doc_key TEXT NOT NULL, doc_path TEXT NOT NULL, settled_by TEXT NOT NULL,
            settled_at TEXT NOT NULL, reviewers_json TEXT NOT NULL, open_threads INTEGER NOT NULL);
        CREATE INDEX review_requests_feature_reviewer ON review_requests (feature, reviewer);
        CREATE INDEX review_answers_feature_doc_key ON review_answers (feature, doc_key);",
    feature_tables: &[
        FeatureTable {
            table: "review_requests",
            column: "feature",
        },
        FeatureTable {
            table: "review_answers",
            column: "feature",
        },
        FeatureTable {
            table: "settle_snapshots",
            column: "feature",
        },
    ],
};

record_enum!(Verdict {
    Approve => "approve",
    Changes => "changes",
});

record_enum!(WithdrawReason {
    Owner => "owner",
    CannotComment => "cannot_comment",
});

// Share the database spelling with the wire and stored settle views.
macro_rules! serde_record_enum {
    ($name:ident) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

serde_record_enum!(Verdict);
serde_record_enum!(WithdrawReason);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestRow {
    pub id: String,
    pub feature: String,
    pub doc_key: String,
    pub doc_path: String,
    pub reviewer: PersonId,
    pub requested_by: PersonId,
    pub note: Option<String>,
    pub requested_at: String,
    pub withdrawn_at: Option<String>,
    pub withdrawn_by: Option<PersonId>,
    pub withdrawn_reason: Option<WithdrawReason>,
}

impl RequestRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            feature: row.get("feature")?,
            doc_key: row.get("doc_key")?,
            doc_path: row.get("doc_path")?,
            reviewer: PersonId(row.get("reviewer")?),
            requested_by: PersonId(row.get("requested_by")?),
            note: row.get("note")?,
            requested_at: row.get("requested_at")?,
            withdrawn_at: row.get("withdrawn_at")?,
            withdrawn_by: row.get::<_, Option<String>>("withdrawn_by")?.map(PersonId),
            withdrawn_reason: row.get("withdrawn_reason")?,
        })
    }
}

pub fn insert_request(tx: &Transaction<'_>, row: &RequestRow) -> Result<()> {
    tx.execute(
        "INSERT INTO review_requests (id, feature, doc_key, doc_path, reviewer, requested_by, note,
            requested_at, withdrawn_at, withdrawn_by, withdrawn_reason)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            row.id,
            row.feature,
            row.doc_key,
            row.doc_path,
            row.reviewer.0,
            row.requested_by.0,
            row.note,
            row.requested_at,
            row.withdrawn_at,
            row.withdrawn_by.as_ref().map(|person| person.0.as_str()),
            row.withdrawn_reason.as_ref().map(WithdrawReason::as_str),
        ],
    )
    .context("insert review request")?;
    Ok(())
}

pub fn requests_of(conn: &Connection, feature: &str, doc_key: &str) -> Result<Vec<RequestRow>> {
    select_rows(
        conn,
        "SELECT * FROM review_requests WHERE feature = ?1 AND doc_key = ?2
         ORDER BY requested_at, id",
        params![feature, doc_key],
        RequestRow::read,
    )
    .context("list review requests")
}

pub fn withdraw(
    tx: &Transaction<'_>,
    id: &str,
    by: Option<&PersonId>,
    reason: WithdrawReason,
    at: &str,
) -> Result<bool> {
    let changed = tx
        .execute(
            "UPDATE review_requests SET withdrawn_by = ?2, withdrawn_reason = ?3, withdrawn_at = ?4
             WHERE id = ?1 AND withdrawn_at IS NULL",
            params![id, by.map(|person| person.0.as_str()), reason.as_str(), at],
        )
        .context("withdraw review request")?;
    Ok(changed == 1)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnswerRow {
    pub id: String,
    pub feature: String,
    pub doc_key: String,
    pub doc_path: String,
    pub reviewer: PersonId,
    pub request: Option<String>,
    pub verdict: Verdict,
    pub note: Option<String>,
    pub thread: Option<String>,
    pub version: String,
    pub answered_at: String,
    pub versions_json: String,
    pub client_id: Option<String>,
}

impl AnswerRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            feature: row.get("feature")?,
            doc_key: row.get("doc_key")?,
            doc_path: row.get("doc_path")?,
            reviewer: PersonId(row.get("reviewer")?),
            request: row.get("request")?,
            verdict: row.get("verdict")?,
            note: row.get("note")?,
            thread: row.get("thread")?,
            version: row.get("version")?,
            answered_at: row.get("answered_at")?,
            versions_json: row.get("versions_json")?,
            client_id: row.get("client_id")?,
        })
    }
}

pub fn insert_answer(tx: &Transaction<'_>, row: &AnswerRow) -> Result<AnswerRow> {
    let inserted = tx
        .query_row(
            "INSERT INTO review_answers (id, feature, doc_key, doc_path, reviewer, request, verdict,
                note, thread, version, answered_at, versions_json, client_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT (reviewer, client_id) DO NOTHING RETURNING *",
            params![
                row.id,
                row.feature,
                row.doc_key,
                row.doc_path,
                row.reviewer.0,
                row.request,
                row.verdict.as_str(),
                row.note,
                row.thread,
                row.version,
                row.answered_at,
                row.versions_json,
                row.client_id,
            ],
            AnswerRow::read,
        )
        .optional()
        .context("insert review answer")?;
    if let Some(inserted) = inserted {
        return Ok(inserted);
    }
    tx.query_row(
        "SELECT * FROM review_answers WHERE reviewer = ?1 AND client_id = ?2",
        params![row.reviewer.0, row.client_id],
        AnswerRow::read,
    )
    .context("read stored answer after repeated client id")
}

pub fn answers_of(conn: &Connection, feature: &str, doc_key: &str) -> Result<Vec<AnswerRow>> {
    select_rows(
        conn,
        "SELECT * FROM review_answers WHERE feature = ?1 AND doc_key = ?2
         ORDER BY answered_at, id",
        params![feature, doc_key],
        AnswerRow::read,
    )
    .context("list review answers")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotRow {
    pub version: String,
    pub feature: String,
    pub doc_key: String,
    pub doc_path: String,
    pub settled_by: PersonId,
    pub settled_at: String,
    pub reviewers_json: String,
    pub open_threads: u32,
}

impl SnapshotRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            version: row.get("version")?,
            feature: row.get("feature")?,
            doc_key: row.get("doc_key")?,
            doc_path: row.get("doc_path")?,
            settled_by: PersonId(row.get("settled_by")?),
            settled_at: row.get("settled_at")?,
            reviewers_json: row.get("reviewers_json")?,
            open_threads: row.get("open_threads")?,
        })
    }
}

pub fn insert_snapshot(tx: &Transaction<'_>, row: &SnapshotRow) -> Result<()> {
    tx.execute(
        "INSERT INTO settle_snapshots (version, feature, doc_key, doc_path, settled_by, settled_at,
            reviewers_json, open_threads) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            row.version,
            row.feature,
            row.doc_key,
            row.doc_path,
            row.settled_by.0,
            row.settled_at,
            row.reviewers_json,
            row.open_threads,
        ],
    )
    .context("insert settle snapshot")?;
    Ok(())
}

pub fn snapshot(conn: &Connection, version: &str) -> Result<Option<SnapshotRow>> {
    conn.query_row(
        "SELECT * FROM settle_snapshots WHERE version = ?1",
        [version],
        SnapshotRow::read,
    )
    .optional()
    .context("read settle snapshot")
}

pub(super) fn reviewed_paths(conn: &Connection, feature: &str) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT doc_path FROM review_requests WHERE feature = ?1
         UNION SELECT doc_path FROM review_answers WHERE feature = ?1
         UNION SELECT doc_path FROM settle_snapshots WHERE feature = ?1",
    )?;
    let rows = statement.query_map([feature], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Update the last known path while preserving the document key and version baselines.
pub fn rename_doc(
    tx: &Transaction<'_>,
    feature: &str,
    doc_key: &str,
    new_path: &str,
) -> Result<()> {
    use crate::plan_session::scope::writes::{doc_owner, DocOwner};
    // The stored path names the docs root it was written under.
    let new_path_ref = std::path::Path::new(new_path);
    let owner = crate::planning::kinds::root_of(new_path_ref)
        .map_or(DocOwner::ProjectWide, |root| doc_owner(new_path_ref, &root));
    let destination = match owner {
        DocOwner::Feature(name) => name,
        DocOwner::Standalone => "",
        DocOwner::ProjectWide => feature,
    };
    for table in ["review_requests", "review_answers", "settle_snapshots"] {
        let sql = format!(
            "UPDATE {table} SET doc_path = ?3, feature = ?4
            WHERE feature = ?1 AND doc_key = ?2"
        );
        tx.execute(&sql, params![feature, doc_key, new_path, destination])
            .with_context(|| format!("rename document in {table}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
