//! Profiles seen by the hosted planner.

use std::sync::{Arc, PoisonError};

use anyhow::{Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::types::Type;
use rusqlite::{params, Connection, OptionalExtension, Row};

use super::{run_hooks, Hook, Records, SchemaPart};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};

pub(super) const SCHEMA: SchemaPart = SchemaPart {
    name: "people",
    sql: "CREATE TABLE people (
        id TEXT PRIMARY KEY, display_name TEXT NOT NULL, email TEXT, avatar TEXT,
        groups_json TEXT NOT NULL, first_seen TEXT NOT NULL, last_seen TEXT NOT NULL);
        CREATE INDEX people_email ON people(lower(email));",
    feature_tables: &[],
};

/// The name shown for a person with no stored profile: an open planner's visitor before they pick
/// a nickname. Their id is an unreadable hash, so it is never shown in its place. The web's
/// `UNNAMED` (`plan/live/person-place.ts`) labels a presence entry with no name the same way.
pub const UNNAMED: &str = "Unnamed";

const BY_ID: &str = "SELECT id, display_name, email, avatar, groups_json FROM people WHERE id = ?1";

/// Returns true for a new person or a change to the stored email address.
pub fn upsert_person(records: &Records, person: &Person, now: DateTime<Utc>) -> Result<bool> {
    records.write(|tx| upsert_in(tx, person, now))
}

/// [`upsert_person`] inside a caller's transaction.
pub(super) fn upsert_in(conn: &Connection, person: &Person, now: DateTime<Utc>) -> Result<bool> {
    let groups = serde_json::to_string(&person.groups).context("encode person groups")?;
    let seen = now.to_rfc3339_opts(SecondsFormat::Nanos, true);
    let previous_email: Option<Option<String>> = conn
        .query_row(
            "SELECT email FROM people WHERE id = ?1",
            [&person.id.0],
            |row| row.get(0),
        )
        .optional()
        .context("read previous person email")?;
    conn.execute(
        "INSERT INTO people (id, display_name, email, avatar, groups_json, first_seen, last_seen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(id) DO UPDATE SET
             display_name = excluded.display_name, email = excluded.email,
             avatar = excluded.avatar, groups_json = excluded.groups_json,
             last_seen = excluded.last_seen",
        params![
            person.id.0,
            person.display_name,
            person.email,
            person.avatar,
            groups,
            seen,
        ],
    )
    .context("upsert person profile")?;
    Ok(previous_email.as_ref() != Some(&person.email))
}

pub fn get(records: &Records, id: &PersonId) -> Result<Option<Person>> {
    records.read(|conn| {
        conn.query_row(BY_ID, [&id.0], person_from_row)
            .optional()
            .context("look up person")
    })
}

pub fn get_many(records: &Records, ids: &[PersonId]) -> Result<Vec<Person>> {
    records.read(|conn| {
        let mut stmt = conn.prepare(BY_ID).context("prepare person lookup")?;
        let mut people = Vec::new();
        for id in ids {
            if let Some(person) = stmt
                .query_row([&id.0], person_from_row)
                .optional()
                .context("look up person")?
            {
                people.push(person);
            }
        }
        Ok::<_, anyhow::Error>(people)
    })
}

pub fn suggest(records: &Records, prefix: &str, limit: usize) -> Result<Vec<Person>> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    // SQLite's built-in case conversion only handles ASCII.
    let prefix = prefix.to_lowercase();
    records
        .read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, display_name, email, avatar, groups_json FROM people
             ORDER BY display_name COLLATE NOCASE, id",
            )?;
            let mut rows = stmt.query([])?;
            let mut people = Vec::new();
            while let Some(row) = rows.next()? {
                let display_name: String = row.get(1)?;
                let email: Option<String> = row.get(2)?;
                if display_name.to_lowercase().starts_with(&prefix)
                    || email.is_some_and(|email| email.to_lowercase().starts_with(&prefix))
                {
                    people.push(person_from_row(row)?);
                    if people.len() == limit {
                        break;
                    }
                }
            }
            Ok::<_, rusqlite::Error>(people)
        })
        .context("suggest people")
}

pub fn last_seen(records: &Records, id: &PersonId) -> Result<Option<DateTime<Utc>>> {
    let seen: Option<String> = records.read(|conn| {
        conn.query_row(
            "SELECT last_seen FROM people WHERE id = ?1",
            [&id.0],
            |row| row.get(0),
        )
        .optional()
        .context("look up person last seen")
    })?;
    seen.map(|text| {
        DateTime::parse_from_rfc3339(&text)
            .map(|time| time.with_timezone(&Utc))
            .context("parse person last_seen as RFC 3339")
    })
    .transpose()
}

pub fn on_new_person(ctx: &PlanContext, hook: Box<Hook<Person>>) {
    if let Some(records) = Records::of(ctx) {
        records
            .new_person_hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(("new-person", Arc::from(hook)));
    }
}

pub fn new_person_seen(ctx: &PlanContext, person: &Person) {
    if let Some(records) = Records::of(ctx) {
        run_hooks(&records.new_person_hooks, ctx, person);
    }
}

fn person_from_row(row: &Row<'_>) -> rusqlite::Result<Person> {
    let groups_json: String = row.get(4)?;
    let groups = serde_json::from_str(&groups_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(4, Type::Text, Box::new(error))
    })?;
    Ok(Person {
        id: PersonId(row.get(0)?),
        display_name: row.get(1)?,
        email: row.get(2)?,
        avatar: row.get(3)?,
        groups,
    })
}
