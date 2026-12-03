//! Mark a pinned completion for the daemon's stall monitor.

mod lock;
#[cfg(test)]
mod tests;

use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

use chrono::Utc;
use serde_json::{json, Number, Value};

use super::super::context::Context;
use super::super::stage_file::{self, StageFile};
use crate::orchestrator::monitor::stall_line::COMPLETION_ACTIVITY;

pub(crate) fn write_completion(ctx: &Context) {
    let (Some(work), Some(stage), Some(session)) = (
        ctx.var("LOOM_WORK_DIR"),
        ctx.var("LOOM_STAGE_ID"),
        ctx.var("LOOM_SESSION_ID"),
    ) else {
        return;
    };
    if !stage_file::is_stage_id(&stage) || !stage_file::is_stage_id(&session) {
        return;
    }
    let work = Path::new(&work);
    let dir = work.join("heartbeat");
    if DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .is_err()
        || !fs::symlink_metadata(&dir).is_ok_and(|meta| meta.is_dir())
        || fs::set_permissions(&dir, Permissions::from_mode(0o700)).is_err()
    {
        return;
    }
    let adjudication = ctx.var("LOOM_SESSION_TYPE").as_deref() == Some("adjudication");
    let name = if adjudication {
        format!("{stage}.adjudication.json")
    } else {
        format!("{stage}.json")
    };
    let file = dir.join(&name);
    let Some(_lock) = lock::Lock::acquire(ctx, &dir.join(format!("{name}.lock"))) else {
        return;
    };
    if is_symlink(&file) {
        return;
    }
    let prior = read_prior(&file).unwrap_or_default();
    if adjudication || owner_is_current(work, &stage, &session, &prior) {
        let data = completion_json(ctx, &stage, &session, &prior);
        let _ = atomic_write(&file, &data);
    }
}

fn owner_is_current(work: &Path, stage: &str, session: &str, prior: &Value) -> bool {
    match stage_file::find(work, stage) {
        StageFile::Unsafe => return false,
        StageFile::Found(path) => {
            if let Some(owner) = stage_file::frontmatter_field(&path, "session").filter(|owner| {
                !owner.is_empty()
                    && owner
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            }) {
                return owner == session;
            }
        }
        StageFile::Missing => {}
    }
    prior_text(&prior["session_id"]).is_none_or(|owner| owner == session)
}

fn read_prior(path: &Path) -> Option<Value> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    serde_json::from_reader(file).ok()
}

fn prior_text(value: &Value) -> Option<String> {
    let text = match value {
        Value::Null | Value::Bool(false) => return None,
        Value::String(s) => s.trim_end_matches('\n').to_owned(),
        value => value.to_string(),
    };
    (!text.is_empty()).then_some(text)
}

fn context_tokens(prior: &Value) -> Option<Number> {
    let text = prior_text(&prior["context_tokens"])?;
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>()
        .map(Number::from)
        .ok()
        .or_else(|| Number::from_f64(text.parse().ok()?))
}

fn completion_json(ctx: &Context, stage: &str, session: &str, prior: &Value) -> Value {
    let timestamp = Utc::now().format("%Y-%m-%dT%H:%M:%S.000Z").to_string();
    json!({
        "stage_id": stage,
        "session_id": session,
        "timestamp": timestamp,
        "progress_at": timestamp,
        "activity_kind": "progress",
        "context_tokens": context_tokens(prior),
        "transcript_path": prior_text(&prior["transcript_path"]),
        "last_tool": "Bash",
        "activity": COMPLETION_ACTIVITY,
        "subagent": ctx.is_subagent(),
    })
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn atomic_write(path: &Path, data: &Value) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut temp, data)?;
    temp.write_all(b"\n")?;
    temp.as_file()
        .set_permissions(Permissions::from_mode(0o600))?;
    if is_symlink(path) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    temp.persist(path)?;
    Ok(())
}
