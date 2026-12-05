use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension, Params};

use super::super::{spans, Credit, CreditRole, Scope, VersionId, VersionRow};
use super::super::{timeline::Cursor, KindFilter, Page, Versions};
use super::path_str;
use crate::plan_server::live::docs::AuthorSpan;
use crate::plan_server::records::Records;

fn read_people(conn: &Connection, id: &VersionId) -> Result<Vec<Credit>> {
    let mut stmt = conn.prepare_cached(
        "SELECT role,author FROM live_version_people
        WHERE version_id=?1 ORDER BY rowid",
    )?;
    let mut rows = stmt.query([&id.0])?;
    let mut people = Vec::new();
    while let Some(row) = rows.next()? {
        people.push(Credit {
            role: CreditRole::from_name(&row.get::<_, String>(0)?)?,
            author: spans::decode_author(&row.get::<_, Vec<u8>>(1)?)?,
        });
    }
    Ok(people)
}

fn rows(db: &Records, clause: &str, params: impl Params) -> Result<Vec<VersionRow>> {
    let sql = format!(
        "SELECT id,kind_data,group_id,path,made_at,added,removed FROM live_versions
        WHERE {clause} ORDER BY made_at DESC,rowid DESC LIMIT ? OFFSET ?"
    );
    db.read(|conn| -> Result<_> {
        let mut stmt = conn.prepare_cached(&sql)?;
        let mut rows = stmt.query(params)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next()? {
            let id = VersionId(row.get(0)?);
            result.push(VersionRow {
                people: read_people(conn, &id)?,
                id,
                kind: serde_json::from_str(&row.get::<_, String>(1)?)?,
                group: VersionId(row.get(2)?),
                path: PathBuf::from(row.get::<_, String>(3)?),
                made_at: row.get::<_, i64>(4)?.try_into()?,
                added: row.get(5)?,
                removed: row.get(6)?,
                commit: None,
            });
        }
        Ok(result)
    })
}

pub(in super::super) fn by_path(
    db: &Records,
    path: &Path,
    skip: usize,
    limit: usize,
) -> Result<Vec<VersionRow>> {
    rows(
        db,
        "path=?",
        params![path_str(path)?, i64::try_from(limit)?, i64::try_from(skip)?],
    )
}

// Return one representative per burst. Compare the cursor with the newest checkpoint
// even when a filtered page displayed an older matching checkpoint as its entry.
fn group_heads(
    db: &Records,
    column: &str,
    value: &str,
    cursor: &Cursor,
    page: &Page,
    limit: usize,
) -> Result<Vec<VersionRow>> {
    let clause = format!(
        "{column}=?1 AND (made_at,rowid) < (?2,?3)
        AND rowid=(SELECT v.rowid FROM live_versions v
            WHERE v.path=live_versions.path AND v.group_id=live_versions.group_id
            ORDER BY v.made_at DESC,v.rowid DESC LIMIT 1)
        AND ((?4 IS NULL AND ?5 IS NULL) OR EXISTS (
            SELECT 1 FROM live_versions v WHERE v.path=live_versions.path
            AND v.group_id=live_versions.group_id AND (?4 IS NULL OR v.kind=?4)
            AND (?5 IS NULL OR EXISTS (SELECT 1 FROM live_version_people p
                WHERE p.version_id=v.id AND p.person_id=?5))))"
    );
    let kind = page.kind.map(|kind| match kind {
        KindFilter::Edit => "edit",
        KindFilter::Settle => "settle",
        KindFilter::Restore => "restore",
        KindFilter::ClaudeTurn => "claude_turn",
        KindFilter::RepositoryChange => "repository_change",
        KindFilter::Commit => "commit",
    });
    rows(
        db,
        &clause,
        params![
            value,
            cursor.sql_time(),
            cursor.record_order,
            kind,
            page.person.as_ref().map(|p| &p.0),
            i64::try_from(limit)?,
            0
        ],
    )
}

pub(in super::super) fn by_feature(
    db: &Records,
    name: &str,
    cursor: &Cursor,
    limit: usize,
) -> Result<Vec<VersionRow>> {
    group_heads(db, "feature", name, cursor, &Page::default(), limit)
}

impl Versions {
    pub(in super::super) fn doc_heads(
        &self,
        path: &Path,
        cursor: &Cursor,
        page: &Page,
        limit: usize,
    ) -> Result<Vec<VersionRow>> {
        group_heads(&self.records, "path", path_str(path)?, cursor, page, limit)
    }

    pub(in super::super) fn stored_cursor(
        &self,
        id: &VersionId,
        group: bool,
    ) -> Result<Option<Cursor>> {
        let condition = if group {
            "(path,group_id)=(SELECT path,group_id FROM live_versions WHERE id=?)"
        } else {
            "id=?"
        };
        let row: Option<(i64, i64)> = self.records.read(|conn| {
            conn.query_row(
                &format!(
                    "SELECT made_at,rowid FROM live_versions WHERE {condition}
                ORDER BY made_at DESC,rowid DESC LIMIT 1"
                ),
                [&id.0],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
        })?;
        row.map(|(time, record_order)| {
            Ok(Cursor {
                time: time.try_into()?,
                record_order,
                branch: None,
            })
        })
        .transpose()
    }

    pub(in super::super) fn stored_interval(
        &self,
        path: &Path,
        low: &Cursor,
        high: &Cursor,
    ) -> Result<Vec<VersionRow>> {
        rows(
            &self.records,
            "path=? AND (made_at,rowid)>(?,?) AND (made_at,rowid)<=(?,?)",
            params![
                path_str(path)?,
                low.sql_time(),
                low.record_order,
                high.sql_time(),
                high.record_order,
                -1,
                0
            ],
        )
    }

    pub(in super::super) fn stored_before_time(
        &self,
        path: &Path,
        time: u64,
    ) -> Result<Option<VersionRow>> {
        Ok(rows(
            &self.records,
            "path=? AND made_at<?",
            params![path_str(path)?, i64::try_from(time)?, 1, 0],
        )?
        .pop())
    }

    /// The newest BeforeMerge version of `path` captured at or before `time` (ms).
    pub(in super::super) fn before_merge_at(
        &self,
        path: &Path,
        time: u64,
    ) -> Result<Option<VersionId>> {
        Ok(rows(
            &self.records,
            "path=? AND cause='before_merge' AND made_at<=?",
            params![path_str(path)?, i64::try_from(time)?, 1, 0],
        )?
        .pop()
        .map(|r| r.id))
    }

    pub(in super::super) fn last_settle(&self, path: &Path) -> Result<Option<VersionId>> {
        Ok(rows(
            &self.records,
            "path=? AND kind='settle'",
            params![path_str(path)?, 1, 0],
        )?
        .pop()
        .map(|r| r.id))
    }

    pub(in super::super) fn stored_feature_path(
        &self,
        feature: &str,
        id: &VersionId,
    ) -> Result<Option<PathBuf>> {
        self.records.read(|conn| {
            conn.query_row(
                "SELECT path FROM live_versions WHERE feature=? AND id=?",
                params![feature, id.0],
                |r| Ok(PathBuf::from(r.get::<_, String>(0)?)),
            )
            .optional()
        })
    }
}

pub(in super::super) fn by_group(
    db: &Records,
    path: &Path,
    group: &VersionId,
) -> Result<Vec<VersionRow>> {
    rows(
        db,
        "path=? AND group_id=?",
        params![path_str(path)?, group.0, -1, 0],
    )
}

pub(in super::super) fn by_id(db: &Records, id: &VersionId) -> Result<Option<VersionRow>> {
    Ok(rows(db, "id=?", params![id.0, 1, 0])?.pop())
}

pub(in super::super) fn blob_path(
    db: &Records,
    path: &Path,
    id: &VersionId,
) -> Result<Option<(PathBuf, bool)>> {
    let path = path_str(path)?;
    db.read(|conn| {
        conn.query_row(
            "SELECT blob_path,cause IS 'removed' FROM live_versions WHERE id=? AND path=?",
            params![id.0, path],
            |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get(1)?)),
        )
        .optional()
    })
}

pub(in super::super) fn spans_for(db: &Records, id: &VersionId) -> Result<Vec<AuthorSpan>> {
    let bytes: Vec<u8> = db.read(|conn| {
        conn.query_row(
            "SELECT spans FROM live_version_spans WHERE version_id=?",
            [&id.0],
            |r| r.get(0),
        )
    })?;
    spans::decode(&bytes)
}

pub(in super::super) struct Last {
    pub id: VersionId,
    pub scope: Scope,
    pub hash: String,
    pub group: VersionId,
    pub made_at: u64,
    pub pause: bool,
}

pub(in super::super) fn last(db: &Records, path: &Path) -> Result<Option<Last>> {
    let path = path_str(path)?;
    db.read(|conn| -> Result<_> {
        let mut stmt = conn.prepare_cached(
            "SELECT l.version_id,l.scope,l.text_hash,v.group_id,
            v.made_at,v.cause IS 'pause' FROM live_last_versions l JOIN live_versions v
            ON v.id=l.version_id WHERE l.path=?",
        )?;
        let mut rows = stmt.query([path])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let scope: String = row.get(1)?;
        let scope = match scope.split_once('/') {
            Some(("features", name)) => Scope::Feature(name.to_owned()),
            Some(("plans", name)) => Scope::Plan(name.to_owned()),
            _ => anyhow::bail!("invalid stored version scope"),
        };
        Ok(Some(Last {
            id: VersionId(row.get(0)?),
            scope,
            hash: row.get(2)?,
            group: VersionId(row.get(3)?),
            made_at: row.get::<_, i64>(4)?.try_into()?,
            pause: row.get(5)?,
        }))
    })
}

pub(in super::super) fn feature_paths(
    db: &Records,
    feature: &str,
) -> Result<std::collections::BTreeSet<PathBuf>> {
    db.read(|conn| -> Result<_> {
        let mut stmt =
            conn.prepare_cached("SELECT DISTINCT path FROM live_versions WHERE feature=?")?;
        let paths = stmt.query_map([feature], |r| Ok(PathBuf::from(r.get::<_, String>(0)?)))?;
        Ok(paths.collect::<rusqlite::Result<_>>()?)
    })
}
