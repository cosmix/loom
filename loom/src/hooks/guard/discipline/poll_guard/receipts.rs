use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{BufRead, Cursor, Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;

use serde_json::Value;

use crate::models::forward_receipt::receipts_path;

use super::{read_discipline, Context};

const MAX_BYTES: u64 = 262_144;

pub(super) fn active(ctx: &Context) -> Option<String> {
    let work = ctx.var("LOOM_WORK_DIR")?;
    let stage = ctx.var("LOOM_STAGE_ID")?;
    let session = ctx.var("LOOM_SESSION_ID")?;
    let path = receipts_path(&read_discipline::resolve(ctx, &work)?, &stage).ok()?;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let start = meta.len().saturating_sub(MAX_BYTES);
    let mut previous = *b"\n";
    if start > 0 {
        file.seek(SeekFrom::Start(start - 1)).ok()?;
        file.read_exact(&mut previous).ok()?;
    }
    let mut body = Vec::new();
    file.take(MAX_BYTES).read_to_end(&mut body).ok()?;
    let mut rows = Cursor::new(body);
    if previous != *b"\n" {
        rows.read_until(b'\n', &mut Vec::new()).ok()?;
    }
    active_from_rows(rows, &session)
}

fn active_from_rows(rows: impl BufRead, session: &str) -> Option<String> {
    let mut states = BTreeMap::new();
    for row in rows.split(b'\n') {
        let row = row.ok()?;
        if row.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let receipt: Value = serde_json::from_slice(&row).ok()?;
        let owner = receipt.get("loom_session_id")?.as_str()?;
        let id = receipt.get("receipt_id")?.as_str()?;
        let closed = match receipt.get("state")?.as_str()? {
            "queued" | "running" => false,
            "succeeded" | "failed" | "canceled" | "timed_out" => true,
            _ => return None,
        };
        if owner == session {
            *states.entry(id.to_owned()).or_insert(false) |= closed;
        }
    }
    let mut active = states
        .into_iter()
        .filter_map(|(id, closed)| (!closed).then_some(id));
    let id = active.next()?;
    (active.next().is_none()
        && id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')))
    .then_some(id)
}
