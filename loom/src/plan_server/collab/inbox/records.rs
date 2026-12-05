//! SQLite records for inbox read state and last-seen document versions.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, Row, Transaction};

use super::super::sql::select_rows;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{FeatureTable, SchemaPart};

pub const SCHEMA: SchemaPart = SchemaPart {
    name: "inbox",
    sql: "CREATE TABLE inbox_reads (person TEXT NOT NULL, feature TEXT NOT NULL,
            item_key TEXT NOT NULL, read_at TEXT, PRIMARY KEY (person, item_key));
        CREATE TABLE last_seen (person TEXT NOT NULL, feature TEXT NOT NULL, doc_key TEXT NOT NULL,
            doc_path TEXT NOT NULL, version TEXT NOT NULL, at TEXT NOT NULL,
            PRIMARY KEY (person, doc_key));
        CREATE TABLE seen_features (person TEXT NOT NULL, feature TEXT NOT NULL,
            opened_at TEXT NOT NULL, PRIMARY KEY (person, feature));",
    feature_tables: &[
        FeatureTable {
            table: "inbox_reads",
            column: "feature",
        },
        FeatureTable {
            table: "last_seen",
            column: "feature",
        },
        FeatureTable {
            table: "seen_features",
            column: "feature",
        },
    ],
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadRow {
    pub person: PersonId,
    pub feature: String,
    pub item_key: String,
    pub read_at: Option<String>,
}

impl ReadRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            person: PersonId(row.get("person")?),
            feature: row.get("feature")?,
            item_key: row.get("item_key")?,
            read_at: row.get("read_at")?,
        })
    }
}

pub fn set_read(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    key: &str,
    read_at: Option<&str>,
) -> Result<()> {
    tx.execute(
        "INSERT INTO inbox_reads (person, feature, item_key, read_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (person, item_key) DO UPDATE SET
            feature = excluded.feature, read_at = excluded.read_at",
        params![person.0, feature, key, read_at],
    )
    .context("set inbox read state")?;
    Ok(())
}

pub fn reads(conn: &Connection, person: &PersonId) -> Result<Vec<ReadRow>> {
    select_rows(
        conn,
        "SELECT * FROM inbox_reads WHERE person = ?1 ORDER BY item_key",
        [&person.0],
        ReadRow::read,
    )
    .context("list inbox read states")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeenRow {
    pub person: PersonId,
    pub feature: String,
    pub doc_key: String,
    pub doc_path: String,
    pub version: String,
    pub at: String,
}

impl SeenRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            person: PersonId(row.get("person")?),
            feature: row.get("feature")?,
            doc_key: row.get("doc_key")?,
            doc_path: row.get("doc_path")?,
            version: row.get("version")?,
            at: row.get("at")?,
        })
    }
}

pub fn set_seen(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    doc_key: &str,
    doc_path: &str,
    version: &str,
    at: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO last_seen (person, feature, doc_key, doc_path, version, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (person, doc_key) DO UPDATE SET feature = excluded.feature,
            doc_path = excluded.doc_path, version = excluded.version, at = excluded.at",
        params![person.0, feature, doc_key, doc_path, version, at],
    )
    .context("set last-seen document version")?;
    Ok(())
}

pub fn seen(conn: &Connection, person: &PersonId, feature: &str) -> Result<Vec<SeenRow>> {
    select_rows(
        conn,
        "SELECT * FROM last_seen WHERE person = ?1 AND feature = ?2 ORDER BY doc_key",
        params![person.0, feature],
        SeenRow::read,
    )
    .context("list last-seen document versions")
}

#[cfg(test)]
mod tests;

pub(super) fn has_opened(conn: &Connection, person: &PersonId, feature: &str) -> Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM seen_features WHERE person = ?1 AND feature = ?2)",
        params![person.0, feature],
        |row| row.get(0),
    )
    .context("check first feature open")
}

pub(super) fn insert_open(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    at: &str,
) -> Result<bool> {
    let inserted = tx
        .execute(
            "INSERT OR IGNORE INTO seen_features (person, feature, opened_at) VALUES (?1, ?2, ?3)",
            params![person.0, feature, at],
        )
        .context("record first feature open")?;
    Ok(inserted != 0)
}

pub(super) fn insert_seen(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    key: &str,
    path: &str,
    version: &str,
    at: &str,
) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO last_seen (person, feature, doc_key, doc_path, version, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![person.0, feature, key, path, version, at],
    )
    .context("record first-seen document version")?;
    Ok(())
}

pub(super) fn drop_seen(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    key: &str,
    path: &str,
) -> Result<bool> {
    let deleted = tx
        .execute(
            "DELETE FROM last_seen
             WHERE person = ?1 AND feature = ?2 AND doc_key = ?3 AND doc_path = ?4",
            params![person.0, feature, key, path],
        )
        .context("drop removed document baseline")?;
    Ok(deleted != 0)
}

pub(super) fn clear_seen(tx: &Transaction<'_>, person: &PersonId, feature: &str) -> Result<()> {
    tx.execute(
        "DELETE FROM last_seen WHERE person = ?1 AND feature = ?2",
        params![person.0, feature],
    )
    .context("clear feature baselines")?;
    Ok(())
}
