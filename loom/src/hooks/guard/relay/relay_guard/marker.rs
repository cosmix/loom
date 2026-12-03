//! Mark the start of an allowed control call for the PostToolUse relay.

use std::fs::{self, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

use crate::hooks::guard::context::Context;

pub(super) fn write(ctx: &Context) {
    let Some(id) = ctx.tool_use_id().filter(|id| valid_id(id)) else {
        return;
    };
    let Some(scratch) = ctx.var("LOOM_SCRATCH_DIR").filter(|dir| !dir.is_empty()) else {
        return;
    };
    let scratch = Path::new(&scratch);
    remove_stale(scratch);
    let path = scratch.join(format!(".pre-{id}"));
    let _ = fs::remove_file(&path);
    // Exclusive creation prevents following a symlink planted after unlinking.
    let _ = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
}

fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn remove_stale(scratch: &Path) {
    let Ok(entries) = fs::read_dir(scratch) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().as_encoded_bytes().starts_with(b".pre-")
            && entry.metadata().is_ok_and(|meta| {
                meta.is_file()
                    && meta.modified().is_ok_and(|mtime| {
                        mtime
                            .elapsed()
                            .is_ok_and(|age| age > Duration::from_secs(3600))
                    })
            })
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}
