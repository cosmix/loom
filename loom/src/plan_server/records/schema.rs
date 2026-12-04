//! Schema ownership and per-part resets.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, Context, Result};
use rusqlite::{Connection, Transaction};
use sha2::{Digest, Sha256};

pub use super::{FeatureTable, SchemaPart};

pub fn all_parts() -> Vec<SchemaPart> {
    use crate::plan_server::hosted::membership::{level_store, store};
    vec![super::people::SCHEMA, store::SCHEMA, level_store::SCHEMA]
}

fn hash(part: &SchemaPart) -> String {
    let mut hasher = Sha256::new();
    hasher.update(part.name.as_bytes());
    hasher.update(b"\0");
    hasher.update(part.sql.as_bytes());
    hex::encode(hasher.finalize())
}

pub(super) struct Changes<'a> {
    reset: BTreeMap<String, String>,
    create: Vec<(&'a SchemaPart, String)>,
}

impl<'a> Changes<'a> {
    pub(super) fn read(conn: &Connection, parts: &'a [SchemaPart]) -> Result<Self> {
        let mut stored = stored_metadata(conn)?;
        let mut reset = BTreeMap::new();
        let mut create = Vec::new();
        let mut names = BTreeSet::new();

        for part in parts {
            if !names.insert(part.name) {
                bail!("duplicate records schema part {}", part.name);
            }
            let hash = hash(part);
            if let Some(previous) = stored.remove(&format!("part:{}", part.name)) {
                if previous == hash {
                    continue;
                }
                reset.insert(part.name.to_owned(), recorded_tables(&stored, part.name)?);
            }
            create.push((part, hash));
        }

        for key in stored.keys() {
            if let Some(name) = key.strip_prefix("part:") {
                reset.insert(name.to_owned(), recorded_tables(&stored, name)?);
            }
        }
        Ok(Self { reset, create })
    }

    pub(super) fn has_resets(&self) -> bool {
        !self.reset.is_empty()
    }

    pub(super) fn apply(self, conn: &mut Connection) -> Result<Vec<String>> {
        let resetting = self.has_resets();
        if resetting {
            // A part is dropped in its entirety, including any cycles between its own tables.
            // Part creation checks that foreign keys stay within the part.
            conn.pragma_update(None, "foreign_keys", false)
                .context("suspend foreign keys for records schema reset")?;
        }
        let tx = conn.transaction().context("begin records schema update")?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT)")
            .context("create records metadata table")?;
        for (name, tables) in &self.reset {
            drop_part(&tx, name, tables).with_context(|| format!("reset records part {name}"))?;
        }
        for (part, hash) in self.create {
            create_part(&tx, part, &hash)
                .with_context(|| format!("create records part {}", part.name))?;
        }
        tx.commit().context("commit records schema update")?;
        if resetting {
            conn.pragma_update(None, "foreign_keys", true)
                .context("restore foreign keys after records schema reset")?;
        }
        Ok(self.reset.into_keys().collect())
    }
}

fn stored_metadata(conn: &Connection) -> Result<BTreeMap<String, String>> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
        [],
        |row| row.get(0),
    )?;
    if !exists {
        return Ok(BTreeMap::new());
    }
    let mut sql = conn.prepare("SELECT key, value FROM meta")?;
    let rows = sql.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn recorded_tables(stored: &BTreeMap<String, String>, name: &str) -> Result<String> {
    stored
        .get(&format!("tables:{name}"))
        .cloned()
        .with_context(|| format!("missing table list for records part {name}"))
}

fn drop_part(tx: &Transaction<'_>, name: &str, tables: &str) -> Result<()> {
    for table in tables.split(',').filter(|name| !name.is_empty()) {
        let lower = table.to_ascii_lowercase();
        if lower == "meta" || lower.starts_with("sqlite_") {
            bail!("invalid recorded table {table} for records part {name}");
        }
        let identifier = table.replace('"', "\"\"");
        tx.execute_batch(&format!("DROP TABLE IF EXISTS \"{identifier}\""))
            .with_context(|| format!("drop records table {table}"))?;
    }
    tx.execute(
        "DELETE FROM meta WHERE key IN (?1, ?2)",
        [format!("part:{name}"), format!("tables:{name}")],
    )?;
    Ok(())
}

fn create_part(tx: &Transaction<'_>, part: &SchemaPart, hash: &str) -> Result<()> {
    let before = table_names(tx)?;
    tx.execute_batch(part.sql)?;
    let after = table_names(tx)?;
    let tables: Vec<_> = after.difference(&before).map(String::as_str).collect();
    for table in &tables {
        if table.contains(',') {
            bail!("records table {table} contains a comma");
        }
        check_foreign_keys(tx, table, &tables)?;
    }
    let tables = tables.join(",");
    tx.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2), (?3, ?4)",
        rusqlite::params![
            format!("part:{}", part.name),
            hash,
            format!("tables:{}", part.name),
            tables
        ],
    )?;
    Ok(())
}

fn table_names(conn: &Connection) -> Result<BTreeSet<String>> {
    let mut sql = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT GLOB 'sqlite_*'",
    )?;
    let names = sql.query_map([], |row| row.get(0))?;
    Ok(names.collect::<rusqlite::Result<_>>()?)
}

fn check_foreign_keys(conn: &Connection, table: &str, tables: &[&str]) -> Result<()> {
    let mut sql = conn.prepare("SELECT \"table\" FROM pragma_foreign_key_list(?1)")?;
    let targets = sql.query_map([table], |row| row.get::<_, String>(0))?;
    for target in targets {
        let target = target?;
        if !tables.iter().any(|name| name.eq_ignore_ascii_case(&target)) {
            bail!("records table {table} references {target} outside its schema part");
        }
    }
    Ok(())
}
