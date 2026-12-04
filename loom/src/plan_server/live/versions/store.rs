mod queries;

use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension, Transaction};

use super::{
    spans, Author, Credit, CreditRole, EditCause, Scope, VersionId, VersionKind, VersionRow,
};
use crate::plan_server::live::docs::AuthorSpan;
use crate::plan_server::records::{FeatureTable, Records, SchemaPart};

pub(super) use queries::{
    blob_path, by_feature, by_group, by_id, by_path, feature_paths, last, spans_for, Last,
};

const fn feature(table: &'static str) -> FeatureTable {
    FeatureTable {
        table,
        column: "feature",
    }
}

pub const SCHEMA: SchemaPart = SchemaPart {
    name: "live_versions",
    feature_tables: &[
        feature("live_versions"), feature("live_version_people"), feature("live_version_spans"),
        feature("live_last_versions"), feature("version_turns"), feature("version_turn_starts"),
    ],
    sql: "
    CREATE TABLE live_versions (
        id TEXT PRIMARY KEY, feature TEXT NOT NULL, scope TEXT NOT NULL,
        path TEXT NOT NULL, blob_path TEXT NOT NULL, kind TEXT NOT NULL, cause TEXT,
        made_at INTEGER NOT NULL, added INTEGER NOT NULL, removed INTEGER NOT NULL,
        turn TEXT, chat TEXT, restored_from TEXT, block_start INTEGER, block_end INTEGER,
        group_id TEXT NOT NULL, kind_data TEXT NOT NULL
    );
    CREATE INDEX version_scope_path ON live_versions(scope, path, made_at DESC);
    CREATE INDEX version_path_time ON live_versions(path, made_at DESC);
    CREATE INDEX version_feature_time ON live_versions(feature, made_at DESC);
    CREATE INDEX version_group ON live_versions(path, group_id, made_at DESC);
    CREATE TABLE live_version_people (
        version_id TEXT NOT NULL, feature TEXT NOT NULL, role TEXT NOT NULL,
        kind TEXT NOT NULL, person_id TEXT, chat TEXT, author BLOB NOT NULL
    );
    CREATE INDEX version_people_id ON live_version_people(version_id);
    CREATE TABLE live_version_spans (version_id TEXT PRIMARY KEY, feature TEXT NOT NULL, spans BLOB NOT NULL);
    CREATE TABLE live_last_versions (
        feature TEXT NOT NULL, scope TEXT NOT NULL, path TEXT NOT NULL UNIQUE,
        version_id TEXT NOT NULL, text_hash TEXT NOT NULL, PRIMARY KEY(scope,path)
    );
    CREATE TABLE version_turns (
        feature TEXT NOT NULL, turn TEXT NOT NULL, path TEXT NOT NULL, start_id TEXT NOT NULL,
        end_id TEXT, PRIMARY KEY(turn,path)
    );
    CREATE TABLE version_turn_starts (turn TEXT PRIMARY KEY, feature TEXT NOT NULL, started_at INTEGER NOT NULL);
    ",
};

fn path_str(path: &Path) -> Result<&str> {
    path.to_str().context("non-UTF-8 version path")
}

fn scope_names(scope: &Scope) -> (&str, String) {
    match scope {
        Scope::Feature(name) => (name, format!("features/{name}")),
        Scope::Plan(slug) => ("", format!("plans/{slug}")),
    }
}

impl Last {
    pub(super) fn kind(&self, db: &Records) -> Result<VersionKind> {
        if self.pause {
            return Ok(VersionKind::Edit {
                cause: EditCause::Pause,
            });
        }
        let data: String = db.read(|conn| {
            conn.query_row(
                "SELECT kind_data FROM live_versions WHERE id=?",
                [&self.id.0],
                |row| row.get(0),
            )
        })?;
        Ok(serde_json::from_str(&data)?)
    }
}

fn kind_name(kind: &VersionKind) -> &'static str {
    match kind {
        VersionKind::Edit { .. } => "edit",
        VersionKind::ClaudeTurn { .. } => "claude_turn",
        VersionKind::RepositoryChange => "repository_change",
        VersionKind::Settle { .. } => "settle",
        VersionKind::Restore { .. } => "restore",
    }
}

fn cause(kind: &VersionKind) -> Option<&'static str> {
    let VersionKind::Edit { cause } = kind else {
        return None;
    };
    Some(match cause {
        EditCause::Pause => "pause",
        EditCause::Interval => "interval",
        EditCause::LastClose => "last_close",
        EditCause::BeforeMerge => "before_merge",
        EditCause::TurnStart { .. } => "turn_start",
        EditCause::Removed => "removed",
    })
}

fn insert_row(tx: &Transaction<'_>, row: &VersionRow, feature: &str, scope: &str) -> Result<()> {
    let path = path_str(&row.path)?;
    let (turn, chat) = match &row.kind {
        VersionKind::ClaudeTurn { turn, chat, .. } => (Some(turn), Some(chat)),
        VersionKind::Edit {
            cause: EditCause::TurnStart { turn },
        } => (Some(turn), None),
        _ => (None, None),
    };
    let (from, block) = match &row.kind {
        VersionKind::Restore { from, block, .. } => (Some(&from.0), block.as_ref()),
        _ => (None, None),
    };
    tx.execute(
        "INSERT INTO live_versions
        (id,feature,scope,path,blob_path,kind,cause,made_at,added,removed,turn,chat,
         restored_from,block_start,block_end,group_id,kind_data)
        VALUES (?1,?2,?3,?4,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
        params![
            row.id.0,
            feature,
            scope,
            path,
            kind_name(&row.kind),
            cause(&row.kind),
            i64::try_from(row.made_at)?,
            row.added,
            row.removed,
            turn,
            chat,
            from,
            block.map(|r| i64::try_from(r.start)).transpose()?,
            block.map(|r| i64::try_from(r.end)).transpose()?,
            row.group.0,
            serde_json::to_string(&row.kind)?
        ],
    )?;
    Ok(())
}

pub(super) fn insert(
    db: &Records,
    scope: &Scope,
    row: &VersionRow,
    runs: &[AuthorSpan],
    hash: &str,
) -> Result<()> {
    insert_with_recovery(db, scope, row, runs, hash, None, true)
}

pub(super) fn insert_with_recovery(
    db: &Records,
    scope: &Scope,
    row: &VersionRow,
    runs: &[AuthorSpan],
    hash: &str,
    endpoint: Option<(&str, &VersionId, Option<&VersionId>)>,
    update_last: bool,
) -> Result<()> {
    let (feature, scope) = scope_names(scope);
    let encoded = spans::encode(runs)?;
    db.write(|tx| -> Result<()> {
        insert_row(tx, row, feature, &scope)?;
        for credit in &row.people {
            insert_credit(tx, &row.id, feature, credit)?;
        }
        tx.execute(
            "INSERT INTO live_version_spans VALUES (?1,?2,?3)",
            params![row.id.0, feature, encoded],
        )?;
        if let Some((turn, start, end)) = endpoint {
            if end.is_none() {
                tx.execute(
                    "INSERT INTO version_turn_starts(turn, feature, started_at) VALUES (?,?,?)
                    ON CONFLICT(turn) DO NOTHING",
                    params![turn, feature, i64::try_from(row.made_at)?],
                )?;
            }
            write_turn_path(tx, feature, turn, path_str(&row.path)?, start, end)?;
        }
        if !update_last {
            return Ok(());
        }
        tx.execute(
            "INSERT INTO live_last_versions (feature,scope,path,version_id,text_hash)
            VALUES (?1,?2,?3,?4,?5) ON CONFLICT(path) DO UPDATE SET feature=excluded.feature,
            scope=excluded.scope, version_id=excluded.version_id, text_hash=excluded.text_hash
            WHERE (SELECT made_at FROM live_versions WHERE id=excluded.version_id) >=
                  (SELECT made_at FROM live_versions WHERE id=live_last_versions.version_id)",
            params![feature, scope, path_str(&row.path)?, row.id.0, hash],
        )?;
        Ok(())
    })
}

fn insert_credit(
    tx: &Transaction<'_>,
    id: &VersionId,
    feature: &str,
    credit: &Credit,
) -> Result<()> {
    let (kind, person, chat) = match &credit.author {
        Author::Claude { chat, .. } => ("claude", None, Some(chat)),
        Author::Person(pid) => ("person", Some(&pid.0), None),
        Author::Repository => ("repository", None, None),
        Author::Suggestion { .. } => anyhow::bail!("suggestion must credit its two people"),
    };
    tx.execute(
        "INSERT INTO live_version_people(version_id,feature,role,kind,person_id,chat,author)
        VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![
            id.0,
            feature,
            credit.role.name(),
            kind,
            person,
            chat,
            spans::author_bytes(&credit.author)
        ],
    )?;
    Ok(())
}

impl CreditRole {
    fn name(self) -> &'static str {
        match self {
            Self::Contributor => "contributor",
            Self::Asker => "asker",
            Self::Restorer => "restorer",
            Self::Settler => "settler",
            Self::Suggester => "suggester",
            Self::Accepter => "accepter",
        }
    }

    fn from_name(name: &str) -> Result<Self> {
        [
            Self::Contributor,
            Self::Asker,
            Self::Restorer,
            Self::Settler,
            Self::Suggester,
            Self::Accepter,
        ]
        .into_iter()
        .find(|role| role.name() == name)
        .context("unknown version credit role")
    }
}

pub(super) fn record_turn_start(
    db: &Records,
    turn: &str,
    feature: &str,
    started_at: u64,
) -> Result<()> {
    let started_at = i64::try_from(started_at)?;
    db.write(|tx| {
        tx.execute(
            "INSERT INTO version_turn_starts VALUES (?,?,?)
        ON CONFLICT(turn) DO NOTHING",
            params![turn, feature, started_at],
        )
    })?;
    Ok(())
}

pub(super) fn started_at(db: &Records, turn: &str) -> Result<Option<u64>> {
    let timestamp: Option<i64> = db.read(|conn| {
        conn.query_row(
            "SELECT started_at FROM version_turn_starts WHERE turn=?",
            [turn],
            |r| r.get(0),
        )
        .optional()
    })?;
    Ok(timestamp.map(u64::try_from).transpose()?)
}

pub(super) fn record_turn_path(
    db: &Records,
    feature: &str,
    turn: &str,
    path: &Path,
    start: &VersionId,
    end: Option<&VersionId>,
) -> Result<()> {
    let path = path_str(path)?;
    db.write(|tx| write_turn_path(tx, feature, turn, path, start, end))
}

fn write_turn_path(
    tx: &Transaction<'_>,
    feature: &str,
    turn: &str,
    path: &str,
    start: &VersionId,
    end: Option<&VersionId>,
) -> Result<()> {
    tx.execute(
        "INSERT INTO version_turns(feature,turn,path,start_id,end_id)
        VALUES (?,?,?,?,?) ON CONFLICT(turn,path) DO UPDATE SET
        end_id=coalesce(excluded.end_id,version_turns.end_id)",
        params![feature, turn, path, start.0, end.map(|id| &id.0)],
    )?;
    Ok(())
}

pub(super) fn turn_ids(
    db: &Records,
    turn: &str,
    path: &Path,
) -> Result<Option<(VersionId, Option<VersionId>)>> {
    let path = path_str(path)?;
    db.read(|conn| {
        conn.query_row(
            "SELECT start_id,end_id FROM version_turns WHERE turn=? AND path=?",
            [turn, path],
            |r| {
                Ok((
                    VersionId(r.get(0)?),
                    r.get::<_, Option<String>>(1)?.map(VersionId),
                ))
            },
        )
        .optional()
    })
}

pub(super) fn delete_feature(db: &Records, feature: &str) -> Result<()> {
    db.write(|tx| -> Result<()> {
        for table in SCHEMA.feature_tables {
            tx.execute(
                &format!("DELETE FROM {} WHERE feature=?", table.table),
                [feature],
            )?;
        }
        Ok(())
    })
}

pub(super) fn merge_baseline(
    db: &Records,
    path: &Path,
    start_time: Option<u64>,
    end_time: u64,
) -> Result<Option<VersionId>> {
    let path = path_str(path)?;
    let start_time = start_time.map(i64::try_from).transpose()?;
    let end_time = i64::try_from(end_time)?;
    db.read(|conn| conn.query_row(
        "SELECT id FROM live_versions WHERE path=?1 AND cause='before_merge' AND made_at<=?3
         AND made_at>=coalesce(?2,0) AND (?2 IS NOT NULL OR rowid>coalesce(
             (SELECT max(rowid) FROM live_versions WHERE path=?1 AND kind='claude_turn' AND made_at<=?3),0))
         ORDER BY made_at,rowid LIMIT 1", params![path, start_time, end_time],
        |r| Ok(VersionId(r.get(0)?))).optional())
}
