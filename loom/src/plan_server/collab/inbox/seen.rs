//! Per-person baselines for documents in a feature.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{DateTime, Utc};
use rusqlite::{Connection, Transaction};
use serde::Serialize;

use super::records;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::versions::VersionId;

pub(super) type DocumentVersion = (String, String, VersionId);

#[derive(Serialize)]
pub(super) struct Change {
    pub doc_key: String,
    pub doc_path: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

pub fn first_open(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    now: DateTime<Utc>,
) -> Result<bool> {
    records::insert_open(tx, person, feature, &now.to_rfc3339())
}

pub fn start_at_first_open(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    docs: &[DocumentVersion],
    now: DateTime<Utc>,
) -> Result<()> {
    let at = now.to_rfc3339();
    for (key, path, version) in docs {
        records::insert_seen(tx, person, feature, key, path, &version.0, &at)?;
    }
    Ok(())
}

pub fn changed(
    conn: &Connection,
    person: &PersonId,
    feature: &str,
    current: &[DocumentVersion],
) -> Result<Vec<String>> {
    Ok(changes(conn, person, feature, current)?
        .into_iter()
        .map(|change| change.doc_key)
        .collect())
}

pub(super) fn changes(
    conn: &Connection,
    person: &PersonId,
    feature: &str,
    current: &[DocumentVersion],
) -> Result<Vec<Change>> {
    let mut previous: BTreeMap<_, _> = records::seen(conn, person, feature)?
        .into_iter()
        .map(|row| (row.doc_key.clone(), row))
        .collect();
    let mut changes = Vec::new();
    for (key, path, version) in current {
        let from = previous.remove(key).map(|row| row.version);
        if from.as_ref() != Some(&version.0) {
            changes.push(Change {
                doc_key: key.clone(),
                doc_path: path.clone(),
                from,
                to: Some(version.0.clone()),
            });
        }
    }
    changes.extend(previous.into_values().map(|row| Change {
        doc_key: row.doc_key,
        doc_path: row.doc_path,
        from: Some(row.version),
        to: None,
    }));
    Ok(changes)
}

pub(super) fn replace(
    tx: &Transaction<'_>,
    person: &PersonId,
    feature: &str,
    docs: &[DocumentVersion],
    now: DateTime<Utc>,
) -> Result<()> {
    first_open(tx, person, feature, now)?;
    records::clear_seen(tx, person, feature)?;
    let at = now.to_rfc3339();
    for (key, path, version) in docs {
        records::set_seen(tx, person, feature, key, path, &version.0, &at)?;
    }
    Ok(())
}
