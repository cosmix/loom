//! The stage's block ledger: one JSON line per refused call, appended to
//! `$LOOM_WORK_DIR/heartbeat/$LOOM_STAGE_ID.blocks.jsonl` for diagnostics.
//! `loom hook blocks` is its only reader.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use super::context::{AgentVerdict, Context};
use super::stage_file::is_stage_id;

/// A ledger past this size is left alone.
const MAX_LEDGER_BYTES: u64 = 4 * 1024 * 1024;
/// The longest subject recorded, in bytes.
const MAX_SUBJECT_BYTES: usize = 300;

/// One ledger row's fields besides the time, stage, session and role.
pub(super) struct Row<'a> {
    pub guard: &'a str,
    pub rule: &'a str,
    pub tool: &'a str,
    pub subject: &'a str,
}

/// Append `row`. Writes nothing on the codex lane (its sandbox denies the
/// state directory), outside a stage session, or when the heartbeat directory
/// or the ledger is anything but a real directory and a regular file of at
/// most 4 MiB. Never fails the guard.
pub(super) fn record(ctx: &Context, row: &Row) {
    if let Some(entry) = Entry::new(ctx, row) {
        entry.append();
    }
}

/// A row with everything it needs from the call read up front, so a thread
/// that holds no `Context` can append it.
pub(super) struct Entry {
    work: PathBuf,
    stage: String,
    /// Every field but the time, which is taken when the row is appended.
    fields: Vec<(&'static str, String)>,
}

impl Entry {
    /// The row for `row`, or `None` when the session records no blocks.
    /// Reads the environment and the payload only.
    pub(super) fn new(ctx: &Context, row: &Row) -> Option<Entry> {
        if ctx.var("LOOM_CODEX_FORWARD").is_some() {
            return None;
        }
        let session = ctx.var("LOOM_SESSION_ID")?;
        let work = PathBuf::from(ctx.var("LOOM_WORK_DIR")?);
        let stage = ctx.var("LOOM_STAGE_ID")?;
        if !work.is_absolute() || !is_stage_id(&stage) {
            return None;
        }
        let role = match ctx.agent_verdict() {
            AgentVerdict::Subagent => "subagent",
            AgentVerdict::Main | AgentVerdict::Unknown => "main",
        };
        let subject = &row.subject[..row.subject.floor_char_boundary(MAX_SUBJECT_BYTES)];
        let fields = vec![
            ("stage", json_string(&stage)),
            ("session", json_string(&session)),
            ("role", json_string(role)),
            ("guard", json_string(row.guard)),
            ("rule", json_string(row.rule)),
            ("tool", json_string(row.tool)),
            ("subject", json_string(subject)),
        ];
        Some(Entry {
            work,
            stage,
            fields,
        })
    }

    pub(super) fn append(self) {
        let Some(file) = ledger_path(&self.work, &self.stage) else {
            return;
        };
        if !ledger_writable(&file) {
            return;
        }
        let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let mut fields = vec![("ts", json_string(&ts))];
        fields.extend(self.fields);
        append_line(&file, &json_object(&fields));
    }
}

/// The ledger path under the work directory, with the heartbeat directory
/// made when missing.
fn ledger_path(work: &Path, stage: &str) -> Option<PathBuf> {
    if !work.is_dir() {
        return None;
    }
    let dir = work.join("heartbeat");
    if fs::symlink_metadata(&dir).is_err() {
        // A racing creator is fine: the check below decides.
        let _ = DirBuilder::new().mode(0o700).create(&dir);
    }
    let real_dir = fs::symlink_metadata(&dir).is_ok_and(|meta| meta.file_type().is_dir());
    real_dir.then(|| dir.join(format!("{stage}.blocks.jsonl")))
}

/// Absent, or a regular non-symlink file of at most `MAX_LEDGER_BYTES`.
fn ledger_writable(file: &Path) -> bool {
    match fs::symlink_metadata(file) {
        Ok(meta) => meta.file_type().is_file() && meta.len() <= MAX_LEDGER_BYTES,
        Err(err) => err.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Open without following a symlink and without blocking on a FIFO swapped
/// in after the check; one write of a short line lands whole under
/// `O_APPEND`.
fn append_line(file: &Path, line: &str) {
    let opened = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(file);
    if let Ok(mut handle) = opened {
        let _ = handle.write_all(format!("{line}\n").as_bytes());
    }
}

/// A compact JSON object of already-encoded values, keys in the given order
/// (the shell guards printed their JSON in this order).
pub(super) fn json_object(fields: &[(&str, String)]) -> String {
    let body: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{}:{value}", json_string(key)))
        .collect();
    format!("{{{}}}", body.join(","))
}

/// `text` as a JSON string literal.
pub(super) fn json_string(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
