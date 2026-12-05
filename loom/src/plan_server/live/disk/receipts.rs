use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use anyhow::{ensure, Result};
use rusqlite::{params, OptionalExtension};

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{Records, SchemaPart};
use crate::plan_server::wire::live_writing::NoticeRange;

pub const SCHEMA: SchemaPart = SchemaPart {
    name: "live_offline_receipts",
    sql: "CREATE TABLE live_offline_receipts (
        draft_id TEXT PRIMARY KEY, person TEXT NOT NULL, path TEXT NOT NULL,
        overlaps TEXT NOT NULL, applied_at TEXT NOT NULL, merged_at_ms INTEGER NOT NULL DEFAULT 0
    )",
    feature_tables: &[],
};

#[derive(Default)]
pub(in crate::plan_server::live) struct DraftLocks(Mutex<HashMap<String, Weak<Mutex<()>>>>);

impl DraftLocks {
    pub(in crate::plan_server::live) fn with<T>(&self, id: &str, f: impl FnOnce() -> T) -> T {
        let slot = {
            let mut slots = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            slots.retain(|_, slot| slot.strong_count() > 0);
            let weak = slots.entry(id.to_owned()).or_default();
            weak.upgrade().unwrap_or_else(|| {
                let slot = Arc::new(Mutex::new(()));
                *weak = Arc::downgrade(&slot);
                slot
            })
        };
        let _draft = slot.lock().unwrap_or_else(PoisonError::into_inner);
        f()
    }
}

pub(in crate::plan_server::live) fn prune(ctx: &PlanContext) {
    if let Some(db) = Records::of(ctx) {
        if let Err(error) = prune_before(&db, "now") {
            tracing::warn!(%error, "could not prune offline draft receipts");
        }
    }
}

/// Deletes receipts applied more than seven days before `now`, a SQLite time value.
fn prune_before(db: &Records, now: &str) -> Result<usize> {
    db.write(|tx| {
        tx.execute(
            "DELETE FROM live_offline_receipts
             WHERE julianday(applied_at) < julianday(?1, '-7 days')",
            [now],
        )
    })
}

pub(in crate::plan_server::live) enum Receipt {
    New,
    AnotherPerson,
    Pending,
    Applied {
        overlaps: Vec<NoticeRange>,
        merged_at_ms: u64,
    },
}

pub(in crate::plan_server::live) fn lookup(
    db: &Records,
    id: &str,
    person: &PersonId,
) -> Result<Receipt> {
    let row = db.read(|conn| {
        conn.query_row(
            "SELECT person, overlaps, merged_at_ms FROM live_offline_receipts WHERE draft_id = ?1",
            [id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()
    })?;
    match row {
        None => Ok(Receipt::New),
        Some((owner, ..)) if owner != person.0 => Ok(Receipt::AnotherPerson),
        Some((_, overlaps, _)) if overlaps == "null" => Ok(Receipt::Pending),
        Some((_, overlaps, merged_at_ms)) => Ok(Receipt::Applied {
            overlaps: serde_json::from_str(&overlaps)?,
            merged_at_ms: u64::try_from(merged_at_ms)?,
        }),
    }
}

// SQLite and the document cannot commit atomically. Reserve durably first so a crash
// or a failed receipt write after applying an edit cannot cause it to be applied again.
pub(in crate::plan_server::live) fn reserve(
    db: &Records,
    id: &str,
    person: &PersonId,
    path: &str,
) -> Result<()> {
    db.write(|tx| {
        tx.execute(
            "INSERT INTO live_offline_receipts (draft_id, person, path, overlaps, applied_at)
             VALUES (?1, ?2, ?3, 'null', datetime('now'))",
            params![id, person.0, path],
        )
    })?;
    Ok(())
}

pub(in crate::plan_server::live) fn cancel(db: &Records, id: &str) -> Result<()> {
    db.write(|tx| {
        tx.execute(
            "DELETE FROM live_offline_receipts WHERE draft_id = ?1 AND overlaps = 'null'",
            [id],
        )
    })?;
    Ok(())
}

pub(in crate::plan_server::live) fn record(
    db: &Records,
    id: &str,
    overlaps: &[NoticeRange],
    merged_at_ms: u64,
) -> Result<()> {
    let json = serde_json::to_string(overlaps)?;
    let merged_at_ms = i64::try_from(merged_at_ms)?;
    let count = db.write(|tx| {
        tx.execute(
            "UPDATE live_offline_receipts
             SET overlaps = ?1, merged_at_ms = ?2, applied_at = datetime('now')
             WHERE draft_id = ?3 AND overlaps = 'null'",
            params![json, merged_at_ms, id],
        )
    })?;
    ensure!(count == 1, "missing offline draft reservation");
    Ok(())
}

#[cfg(test)]
#[path = "receipts_tests.rs"]
mod tests;
