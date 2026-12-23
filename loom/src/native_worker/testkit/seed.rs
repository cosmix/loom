use crate::native_worker::model::Provider;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::native_worker::model::{NativeEvent, NativeManifest, NATIVE_DEADLINE_SECS};
use crate::native_worker::store::{create_invocation, EventLog};

pub(crate) fn seed_invocation(work: &Path, stage: &str, started: bool) -> PathBuf {
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: stage.into(),
        unit_id: "unit-1".into(),
        invocation_id: "inv-0123456789abcdef0123456789abcdef".into(),
        owner_session_id: "session-1".into(),
        workspace_root: work.to_path_buf(),
        brief_path: work.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gpt-6.1-terra".into(),
        effort: "xhigh".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: chrono::Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(work, &manifest, b"brief").unwrap();
    if started {
        EventLog::open(&dir)
            .unwrap()
            .append(NativeEvent::ThreadStarted {
                thread_id: "thread-n".into(),
            })
            .unwrap();
    }
    dir
}
