//! The `levels` records part: planner levels, their log and the first sign-in raise.

use anyhow::{Context, Result};
use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::levels::PlannerLevel;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::SchemaPart;
use crate::plan_server::wire::hosted::{PersonLevelView, PersonView};

pub(crate) const SCHEMA: SchemaPart = SchemaPart {
    name: "levels",
    sql: "CREATE TABLE levels (person_id TEXT PRIMARY KEY, level TEXT NOT NULL,
            set_by TEXT NOT NULL, set_at TEXT NOT NULL);
        CREATE TABLE level_log (id INTEGER PRIMARY KEY, subject TEXT NOT NULL, level TEXT,
            actor_id TEXT NOT NULL, at TEXT NOT NULL);
        CREATE TABLE level_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        INSERT INTO level_meta (key, value) VALUES ('first_raise', 'open');",
    feature_tables: &[],
};

/// The level stored for `id`; a person with no row has none.
pub(crate) fn stored_level(
    conn: &Connection,
    id: &PersonId,
) -> rusqlite::Result<Option<PlannerLevel>> {
    let level: Option<String> = conn
        .query_row(
            "SELECT level FROM levels WHERE person_id = ?1",
            [&id.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(parse_level(level.as_deref()))
}

fn parse_level(level: Option<&str>) -> Option<PlannerLevel> {
    match level {
        Some("superowner") => Some(PlannerLevel::Superowner),
        Some("owner") => Some(PlannerLevel::Owner),
        _ => None,
    }
}

pub(super) fn person_email(conn: &Connection, id: &PersonId) -> Result<Option<Option<String>>> {
    conn.query_row("SELECT email FROM people WHERE id = ?1", [&id.0], |row| {
        row.get(0)
    })
    .optional()
    .context("look up level subject")
}

pub(super) fn first_raise_available(conn: &Connection) -> Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM level_meta WHERE key = 'first_raise' AND value = 'open')
            AND NOT EXISTS(SELECT 1 FROM levels WHERE level = 'superowner')",
        [],
        |row| row.get(0),
    )
    .context("check first sign-in raise")
}

pub(super) fn close_first_raise(tx: &Transaction<'_>) -> Result<()> {
    tx.execute(
        "UPDATE level_meta SET value = 'closed' WHERE key = 'first_raise' AND value = 'open'",
        [],
    )
    .context("close first sign-in raise")?;
    Ok(())
}

pub(super) fn has_other_superowner(conn: &Connection, id: &PersonId) -> Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM levels WHERE level = 'superowner' AND person_id != ?1)",
        [&id.0],
        |row| row.get(0),
    )
    .context("check for another stored superowner")
}

pub(super) fn write_level(
    tx: &Transaction<'_>,
    subject: &PersonId,
    level: Option<PlannerLevel>,
    actor: Option<&PersonId>,
) -> Result<()> {
    let at = Utc::now().to_rfc3339_opts(SecondsFormat::Nanos, true);
    let actor = actor.map_or("system", |id| id.0.as_str());
    let level = match level {
        Some(PlannerLevel::Superowner) => Some("superowner"),
        Some(PlannerLevel::Owner) => Some("owner"),
        None => None,
    };
    if let Some(level) = level {
        tx.execute(
            "INSERT INTO levels (person_id, level, set_by, set_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(person_id) DO UPDATE SET level = excluded.level,
               set_by = excluded.set_by, set_at = excluded.set_at",
            params![subject.0, level, actor, at],
        )
        .context("store planner level")?;
    } else {
        tx.execute("DELETE FROM levels WHERE person_id = ?1", [&subject.0])
            .context("remove planner level")?;
    }
    tx.execute(
        "INSERT INTO level_log (subject, level, actor_id, at) VALUES (?1, ?2, ?3, ?4)",
        params![subject.0, level, actor, at],
    )
    .context("log planner level change")?;
    Ok(())
}

pub(super) fn people_levels(conn: &Connection) -> Result<Vec<PersonLevelView>> {
    let mut stmt = conn.prepare(
        "SELECT people.id, display_name, email, avatar, level
         FROM people LEFT JOIN levels ON people.id = levels.person_id",
    )?;
    let rows = stmt.query_map([], |row| {
        let level: Option<String> = row.get(4)?;
        Ok(PersonLevelView {
            person: PersonView {
                id: row.get(0)?,
                display_name: row.get(1)?,
                email: row.get(2)?,
                avatar: row.get(3)?,
            },
            level: parse_level(level.as_deref()),
            configured: false,
        })
    })?;
    rows.collect::<rusqlite::Result<_>>()
        .context("list planner people")
}

pub(super) struct LogEntry {
    pub subject: String,
    pub level: Option<PlannerLevel>,
    pub actor: Option<String>,
    pub at: String,
}

pub(super) fn recent_log(conn: &Connection) -> Result<Vec<LogEntry>> {
    let mut stmt = conn
        .prepare("SELECT subject, level, actor_id, at FROM level_log ORDER BY id DESC LIMIT 200")?;
    let rows = stmt.query_map([], |row| {
        let level: Option<String> = row.get(1)?;
        let actor: String = row.get(2)?;
        Ok(LogEntry {
            subject: row.get(0)?,
            level: parse_level(level.as_deref()),
            actor: (actor != "system").then_some(actor),
            at: row.get(3)?,
        })
    })?;
    rows.collect::<rusqlite::Result<_>>()
        .context("list planner level changes")
}
