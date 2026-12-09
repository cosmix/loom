//! Per-agent TSV counters of one session, shared with the shell hooks
//! (`read-guard.sh`, `post-tool-use.sh`, `spawn-guard.sh`,
//! `subagent-stop.sh`): the path and row format stay byte-compatible with
//! theirs.
//!
//! A row is its fields, tab-joined, plus a UTC timestamp column. A stage
//! session keeps `$LOOM_WORK_DIR/hooks/<kind>/$LOOM_SESSION_ID/<agent>.tsv`;
//! any other session `${TMPDIR:-/tmp}/loom-<kind>/<session_id>/<agent>.tsv`.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::fs::stage_admission::flock_within;

use super::context::Context;

/// Rows a ledger keeps; older rows are trimmed on append.
pub(crate) const MAX_ROWS: usize = 300;

/// `raw` when it is a safe path component (`[A-Za-z0-9][A-Za-z0-9._-]*`),
/// else `main`. Agent and session ids come from the payload, so neither may
/// walk out of the ledger directory; `_`-prefixed names stay free for
/// session files such as `_shared.tsv`.
pub(crate) fn sanitize_id(raw: &str) -> String {
    let mut chars = raw.chars();
    let safe = chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if safe {
        raw.to_string()
    } else {
        "main".to_string()
    }
}

/// The calling agent's ledger of `kind` (the payload's `agent_id`; the main
/// agent is `main`).
pub(crate) fn ledger_file(ctx: &Context, kind: &str) -> PathBuf {
    let agent = ctx.payload()["agent_id"].as_str().unwrap_or("");
    ledger_file_for(ctx, kind, agent)
}

/// The ledger of `kind` for `agent`.
pub(crate) fn ledger_file_for(ctx: &Context, kind: &str, agent: &str) -> PathBuf {
    let stage_root = match (
        ctx.var("LOOM_WORK_DIR"),
        ctx.var("LOOM_SESSION_ID"),
        ctx.var("LOOM_STAGE_ID"),
    ) {
        (Some(work), Some(session), Some(_)) if Path::new(&work).is_dir() => {
            Some((Path::new(&work).join("hooks").join(kind), session))
        }
        _ => None,
    };
    let (root, session) = stage_root.unwrap_or_else(|| {
        let tmp = ctx.var("TMPDIR").unwrap_or_else(|| "/tmp".to_string());
        let session = ctx.session_id().unwrap_or("unknown").to_string();
        (Path::new(&tmp).join(format!("loom-{kind}")), session)
    });
    root.join(sanitize_id(&session))
        .join(format!("{}.tsv", sanitize_id(agent)))
}

/// Rows of `file` whose first column is exactly `key`; 0 when unreadable.
pub(crate) fn count(file: &Path, key: &str) -> usize {
    let Some(text) = read_regular(file) else {
        return 0;
    };
    text.lines()
        .filter(|line| line.split('\t').next() == Some(key))
        .count()
}

/// Append one row, then trim the ledger to `MAX_ROWS`. Refuses a
/// symlinked file, directory or parent: a planted directory symlink in a
/// shared `/tmp` would redirect every write. Directories are 0700, the file
/// 0600. Never fails: a lost row must not change a guard's decision.
pub(crate) fn append(file: &Path, fields: &[&str]) {
    let Some(mut handle) = open_for_append(file, false) else {
        return;
    };
    if handle.write_all(row(fields).as_bytes()).is_err() {
        return;
    }
    let _ = handle.set_permissions(Permissions::from_mode(0o600));
    cap(file);
}

/// [`append`] the row `fields` only when no row's first column is
/// `fields[0]` yet, deciding under an exclusive lock on the ledger so that
/// concurrent callers append it once. True when this call appended. A lock
/// held past `wait`, or any I/O failure, appends nothing and returns false.
///
/// Only callers of this function take the lock; the shell hooks append to
/// their own ledger kinds unlocked, so a kind written here must not be
/// written by them.
pub(crate) fn append_once(file: &Path, fields: &[&str], wait: Duration) -> bool {
    let Some(key) = fields.first() else {
        return false;
    };
    let Some(handle) = open_for_append(file, true) else {
        return false;
    };
    if !handle.metadata().is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let lock = OwnedFd::from(handle);
    if flock_within(&lock, wait).is_err() {
        return false;
    }
    let mut handle = File::from(lock);
    let mut text = String::new();
    if handle.read_to_string(&mut text).is_err()
        || text
            .lines()
            .any(|line| line.split('\t').next() == Some(*key))
        || handle.write_all(row(fields).as_bytes()).is_err()
    {
        return false;
    }
    let _ = handle.set_permissions(Permissions::from_mode(0o600));
    cap(file);
    true
}

/// The ledger opened to append (and to read, with `read`), created 0600 in a
/// private directory; `None` for a symlinked file or directory.
fn open_for_append(file: &Path, read: bool) -> Option<File> {
    let dir = file.parent()?;
    if !private_dir(dir) || is_symlink(file) {
        return None;
    }
    OpenOptions::new()
        .read(read)
        .append(true)
        .create(true)
        .mode(0o600)
        // Without O_NONBLOCK a planted FIFO would hang the hook in `open`.
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(file)
        .ok()
}

/// `fields` tab-joined with a UTC timestamp column, newline-terminated.
fn row(fields: &[&str]) -> String {
    let mut row: Vec<String> = fields
        .iter()
        .map(|field| field.replace(['\t', '\n'], ""))
        .collect();
    row.push(
        chrono::Utc::now()
            .format("%Y-%m-%dT%H:%M:%S.000Z")
            .to_string(),
    );
    format!("{}\n", row.join("\t"))
}

/// The text of a regular file; `None` for anything else, since reading a
/// planted FIFO would hang the hook.
fn read_regular(file: &Path) -> Option<String> {
    let mut handle = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(file)
        .ok()?;
    if !handle.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    handle.read_to_string(&mut text).ok()?;
    Some(text)
}

/// Make `dir` (and its parent) 0700 when missing; false when either is a
/// symlink or `dir` cannot be made.
fn private_dir(dir: &Path) -> bool {
    if is_symlink(dir) || dir.parent().is_some_and(is_symlink) {
        return false;
    }
    if !dir.is_dir() {
        if let Some(parent) = dir.parent() {
            let _ = DirBuilder::new().recursive(true).mode(0o700).create(parent);
        }
        if DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .is_err()
        {
            return false;
        }
    }
    // Through a handle opened without following a symlink swapped in after
    // the check above.
    let opened = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(dir);
    if let Ok(handle) = opened {
        let _ = handle.set_permissions(Permissions::from_mode(0o700));
    }
    true
}

/// Keep the newest `MAX_ROWS` rows; any failure leaves the file as it is.
fn cap(file: &Path) {
    let Some(text) = read_regular(file) else {
        return;
    };
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= MAX_ROWS {
        return;
    }
    let Some(dir) = file.parent() else {
        return;
    };
    let Ok(mut tmp) = tempfile::NamedTempFile::new_in(dir) else {
        return;
    };
    let kept = lines[lines.len() - MAX_ROWS..].join("\n") + "\n";
    let private = tmp
        .as_file()
        .set_permissions(Permissions::from_mode(0o600))
        .is_ok();
    if private && tmp.write_all(kept.as_bytes()).is_ok() {
        let _ = tmp.persist(file);
    }
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}
