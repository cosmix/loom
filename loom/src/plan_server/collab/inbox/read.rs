//! Mark derived inbox items read or unread.

use std::collections::HashSet;
use std::time::Duration;

use anyhow::{ensure, Result};
use chrono::{DateTime, Utc};
use rusqlite::Transaction;

use super::{derive, records};
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::inbox::InboxItem;

pub(super) const MAX_KEYS: usize = 1024;

/// Mark keys belonging to this person in the records store. HTTP callers use the
/// context-filtered items so that missing features and open-planner policy also apply.
pub fn mark(
    tx: &Transaction<'_>,
    person: &PersonId,
    keys: &[String],
    read: bool,
    now: DateTime<Utc>,
) -> Result<()> {
    ensure!(keys.len() <= MAX_KEYS, "too many inbox keys");
    let superowners = select_rows(
        tx,
        "SELECT person_id FROM levels WHERE level = 'superowner' AND person_id = ?1",
        [&person.0],
        |row| row.get(0).map(PersonId),
    )?;
    let items = derive::items_for(tx, person, now, Duration::MAX, &superowners)?;
    mark_current(tx, person, &items, Some(keys), read, now)
}

/// With no key filter, mark all items in the caller's current inbox.
pub(super) fn mark_current(
    tx: &Transaction<'_>,
    person: &PersonId,
    items: &[InboxItem],
    keys: Option<&[String]>,
    read: bool,
    now: DateTime<Utc>,
) -> Result<()> {
    let keys = keys.map(|keys| keys.iter().collect::<HashSet<_>>());
    let at = read.then(|| now.to_rfc3339());
    for item in items {
        if keys.as_ref().is_none_or(|keys| keys.contains(&item.key)) {
            records::set_read(
                tx,
                person,
                item.feature.as_deref().unwrap_or_default(),
                &item.key,
                at.as_deref(),
            )?;
        }
    }
    Ok(())
}
