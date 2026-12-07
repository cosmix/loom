//! Open planner nicknames are unique per planner: two names that differ only in case or padding
//! count as one, and a name another visitor holds is stored with the next free number. Names from
//! a sign-in provider are the provider's and are never numbered.

use std::collections::HashSet;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::Connection;

use super::{people, Records};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::live::name_key;

/// The longest nickname, in characters. A number added to a taken name fits inside it.
pub const MAX_NICKNAME_CHARS: usize = 32;

/// `wanted` (trimmed, 1 to [`MAX_NICKNAME_CHARS`] characters) as it is stored when the names in
/// `taken` (as `name_key`s) belong to others: unchanged when free, else numbered from 2 with
/// the lowest free number. A taken name that is itself a numbered form of a taken name counts on
/// from that name ("Dana 2" typed while "Dana" and "Dana 2" are held is "Dana 3"); any other name
/// ending in a number keeps it ("Route 66" taken is "Route 66 2"). The base is shortened, never
/// the number, to keep the limit.
pub fn free_name(wanted: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(&name_key(wanted)) {
        return wanted.to_owned();
    }
    let stem = numbered_stem(wanted)
        .filter(|stem| taken.contains(&name_key(stem)))
        .unwrap_or(wanted);
    let mut number = 2usize;
    loop {
        let candidate = numbered(stem, number);
        if !taken.contains(&name_key(&candidate)) {
            return candidate;
        }
        number += 1;
    }
}

/// "Dana" for "Dana 2": the name before a final space and run of digits.
fn numbered_stem(name: &str) -> Option<&str> {
    let (stem, digits) = name.rsplit_once(' ')?;
    let stem = stem.trim_end();
    let digits_only = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    (digits_only && !stem.is_empty()).then_some(stem)
}

fn numbered(stem: &str, number: usize) -> String {
    let suffix = format!(" {number}");
    let room = MAX_NICKNAME_CHARS.saturating_sub(suffix.len());
    let base: String = stem.chars().take(room).collect();
    format!("{}{suffix}", base.trim_end())
}

/// The `name_key`s of every open visitor's name other than `id`'s.
fn taken_by_others(conn: &Connection, id: &PersonId) -> Result<HashSet<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT display_name FROM people
             WHERE substr(id, 1, 5) = 'nick:' AND id <> ?1 AND display_name <> ''",
        )
        .context("prepare nickname holders")?;
    let names = stmt.query_map([&id.0], |row| row.get::<_, String>(0))?;
    names
        .map(|name| name.map(|name| name_key(&name)))
        .collect::<rusqlite::Result<_>>()
        .context("read nickname holders")
}

/// The name `id` would be stored under for `wanted` now.
pub fn name_for(records: &Records, id: &PersonId, wanted: &str) -> Result<String> {
    records.read(|conn| Ok::<_, anyhow::Error>(free_name(wanted, &taken_by_others(conn, id)?)))
}

/// Stores `person` under the free form of their nickname. The check and the write are one
/// transaction, so two people saving one name at once get different names. Returns the stored
/// person and whether they are new.
pub fn save_nickname(
    records: &Records,
    person: &Person,
    now: DateTime<Utc>,
) -> Result<(Person, bool)> {
    records.write(|tx| {
        let taken = taken_by_others(tx, &person.id)?;
        let stored = Person {
            display_name: free_name(&person.display_name, &taken),
            ..person.clone()
        };
        let new = people::upsert_in(tx, &stored, now)?;
        Ok::<_, anyhow::Error>((stored, new))
    })
}
