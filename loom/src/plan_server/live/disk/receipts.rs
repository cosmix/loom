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
        overlaps TEXT NOT NULL, applied_at TEXT NOT NULL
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
        if let Err(error) = db.write(|tx| tx.execute(
            "DELETE FROM live_offline_receipts WHERE julianday(applied_at) < julianday('now','-7 days')",
            [],
        )) {
            tracing::warn!(%error, "could not prune offline draft receipts");
        }
    }
}

pub(in crate::plan_server::live) enum Receipt {
    New,
    AnotherPerson,
    Pending,
    Applied(Vec<NoticeRange>),
}

pub(in crate::plan_server::live) fn lookup(
    db: &Records,
    id: &str,
    person: &PersonId,
) -> Result<Receipt> {
    let row = db.read(|conn| {
        conn.query_row(
            "SELECT person, overlaps FROM live_offline_receipts WHERE draft_id = ?1",
            [id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
    })?;
    match row {
        None => Ok(Receipt::New),
        Some((owner, _)) if owner != person.0 => Ok(Receipt::AnotherPerson),
        Some((_, overlaps)) if overlaps == "null" => Ok(Receipt::Pending),
        Some((_, overlaps)) => Ok(Receipt::Applied(serde_json::from_str(&overlaps)?)),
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
            "INSERT INTO live_offline_receipts VALUES (?1, ?2, ?3, 'null', datetime('now'))",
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
) -> Result<()> {
    let json = serde_json::to_string(overlaps)?;
    let count = db.write(|tx| {
        tx.execute(
            "UPDATE live_offline_receipts SET overlaps = ?1, applied_at = datetime('now')
         WHERE draft_id = ?2 AND overlaps = 'null'",
            params![json, id],
        )
    })?;
    ensure!(count == 1, "missing offline draft reservation");
    Ok(())
}
