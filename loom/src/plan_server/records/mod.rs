//! The planner's SQLite records store: the hosted one, and the solo planner's chats (`solo`).

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags, Transaction};

use super::context::PlanContext;
use super::hosted::identity::Person;
use super::hosted::oplog::{self, OpEvent};

pub mod deletion;
pub mod nicknames;
pub mod people;
pub mod schema;
pub(crate) mod solo;

const DATABASE: &str = "records.sqlite";
type Hook<T> = dyn Fn(&PlanContext, &T) + Send + Sync;
type Hooks<T> = Mutex<Vec<(&'static str, Arc<Hook<T>>)>>;

#[derive(Clone, Copy)]
pub struct FeatureTable {
    pub table: &'static str,
    pub column: &'static str,
}

#[derive(Clone, Copy)]
pub struct SchemaPart {
    pub name: &'static str,
    pub sql: &'static str,
    pub feature_tables: &'static [FeatureTable],
}

pub struct Records {
    conn: Mutex<Connection>,
    reset_parts: Vec<String>,
    backup: Option<PathBuf>,
    feature_deleted_hooks: Hooks<str>,
    new_person_hooks: Hooks<Person>,
}

impl Records {
    pub fn open(dir: &Path, parts: &[SchemaPart]) -> Result<Self> {
        let dir = dir
            .canonicalize()
            .with_context(|| format!("resolve records directory {}", dir.display()))?;
        let mut conn = open_connection(&dir)?;
        let changes = schema::Changes::read(&conn, parts).context("read records schema")?;
        // The first schema read opens the WAL and SHM files.
        for sidecar in sidecars(&dir) {
            if existing_file(&sidecar)? {
                make_private(&sidecar)?;
            }
        }
        let backup = if changes.has_resets() {
            Some(back_up(&conn, &dir, Utc::now())?)
        } else {
            None
        };
        let reset_parts = changes.apply(&mut conn).context("update records schema")?;
        Ok(Self {
            conn: Mutex::new(conn),
            reset_parts,
            backup,
            feature_deleted_hooks: Mutex::default(),
            new_person_hooks: Mutex::default(),
        })
    }

    pub fn reset_parts(&self) -> &[String] {
        &self.reset_parts
    }

    pub fn backup(&self) -> Option<&Path> {
        self.backup.as_deref()
    }

    pub fn of(ctx: &PlanContext) -> Option<Arc<Self>> {
        ctx.hosted().map(|hosted| Arc::clone(&hosted.records))
    }

    pub fn read<T, E>(&self, f: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T>
    where
        E: Into<anyhow::Error>,
    {
        let conn = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        f(&conn)
            .map_err(Into::<anyhow::Error>::into)
            .context("read planner records")
    }

    /// Commits on success. Dropping the transaction rolls it back on error or panic.
    pub fn write<T, E>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T, E>) -> Result<T>
    where
        E: Into<anyhow::Error>,
    {
        let mut conn = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = conn.transaction().context("begin records write")?;
        let value = f(&tx)
            .map_err(Into::<anyhow::Error>::into)
            .context("write planner records")?;
        tx.commit().context("commit records write")?;
        Ok(value)
    }

    pub(super) fn run_feature_deleted(&self, ctx: &PlanContext, feature: &str) {
        run_hooks(&self.feature_deleted_hooks, ctx, feature);
    }
}

pub fn on_feature_deleted(ctx: &PlanContext, name: &'static str, hook: Box<Hook<str>>) {
    if let Some(records) = ctx.chat_records() {
        let mut hooks = records
            .feature_deleted_hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let hook = Arc::from(hook);
        if let Some((_, previous)) = hooks.iter_mut().find(|(label, _)| *label == name) {
            let previous = std::mem::replace(previous, hook);
            drop(hooks);
            drop(previous);
        } else {
            hooks.push((name, hook));
        }
    }
}

fn run_hooks<T: ?Sized>(hooks: &Hooks<T>, ctx: &PlanContext, value: &T) {
    let hooks = hooks.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for (name, hook) in hooks {
        if catch_unwind(AssertUnwindSafe(|| hook(ctx, value))).is_err() {
            oplog::emit(&OpEvent::Warning {
                message: format!("{name} hook panicked"),
            });
        }
    }
}

fn open_connection(dir: &Path) -> Result<Connection> {
    let path = dir.join(DATABASE);
    existing_file(&path)?;
    for sidecar in sidecars(dir) {
        existing_file(&sidecar)?;
    }
    let conn = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_NOFOLLOW | OpenFlags::default(),
    )
    .with_context(|| format!("open records database {}", path.display()))?;
    make_private(&path)?;
    conn.busy_timeout(Duration::from_secs(5))
        .context("set records busy timeout")?;
    let mode: String = conn
        .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
        .context("enable WAL for records")?;
    if !mode.eq_ignore_ascii_case("wal") {
        bail!("could not enable WAL for records: SQLite returned {mode}");
    }
    conn.pragma_update(None, "foreign_keys", true)
        .context("enable records foreign keys")?;
    Ok(conn)
}

fn sidecars(dir: &Path) -> [PathBuf; 2] {
    [
        dir.join("records.sqlite-wal"),
        dir.join("records.sqlite-shm"),
    ]
}

fn existing_file(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            bail!("records file is a symlink: {}", path.display())
        }
        Ok(metadata) if !metadata.is_file() => {
            bail!("records path is not a regular file: {}", path.display())
        }
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("inspect {}", path.display())),
    }
}

fn make_private(path: &Path) -> Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .with_context(|| format!("set private permissions on {}", path.display()))
}

fn back_up(conn: &Connection, dir: &Path, now: DateTime<Utc>) -> Result<PathBuf> {
    let path = backup_path(dir, now).context("choose records backup path")?;
    let filename = path
        .to_str()
        .with_context(|| format!("records backup path is not UTF-8: {}", path.display()))?;
    let result = conn
        .execute("VACUUM INTO ?1", [filename])
        .with_context(|| format!("back up records to {}", path.display()))
        .and_then(|_| make_private(&path));
    if result.is_err() {
        // SQLite can leave an incomplete destination after a failed copy.
        let _ = fs::remove_file(&path);
    }
    result?;
    Ok(path)
}

fn backup_path(dir: &Path, now: DateTime<Utc>) -> Result<PathBuf> {
    let stem = format!("{DATABASE}.{}", now.format("%Y%m%dT%H%M%SZ"));
    let mut path = dir.join(format!("{stem}.old"));
    for number in 2u64.. {
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error).with_context(|| format!("inspect {}", path.display())),
            Ok(_) => path = dir.join(format!("{stem}-{number}.old")),
        }
    }
    bail!("ran out of records backup names")
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod deletion_tests;
#[cfg(test)]
mod nicknames_tests;
#[cfg(test)]
mod people_tests;
#[cfg(test)]
mod records_tests;
#[cfg(test)]
mod solo_contract_tests;
