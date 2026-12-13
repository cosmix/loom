use std::path::Path;

use chrono::Utc;

use crate::native_worker::index::{stage_disposition, NativeDisposition};
use crate::subagent_lifecycle::claude_running::{claude_start_running, unpaired_start_bound};
use crate::subagent_lifecycle::store::{replay, ChildDisposition};

pub(super) fn session_child_disposition(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
) -> ChildDisposition {
    let native = stage_disposition(work_dir, stage_id);
    if let NativeDisposition::Unverified(reason) = native {
        return ChildDisposition::Unknown(reason);
    }
    let index = match replay(work_dir) {
        Ok(index) => index,
        Err(error) => return ChildDisposition::Unknown(error.to_string()),
    };
    match index.session_child_disposition(stage_id, session_id) {
        ChildDisposition::NoChildren
            if matches!(native, NativeDisposition::Active(_))
                || claude_start_running(
                    &index,
                    work_dir,
                    stage_id,
                    session_id,
                    Utc::now(),
                    unpaired_start_bound(work_dir, stage_id),
                ) =>
        {
            ChildDisposition::Active
        }
        journal => journal,
    }
}
