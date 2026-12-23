use loom::native_worker::model::Provider;
use std::path::{Path, PathBuf};

use loom::native_worker::ids::{mint_invocation_id, NATIVE_DEADLINE_SECS};
use loom::native_worker::model::{NativeEvent, NativeManifest};
use loom::native_worker::store::{create_invocation, EventLog};

pub(super) fn seed(work: &Path, stage: &str, session: &str, thread: &str) -> PathBuf {
    let brief = b"fixture brief";
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: stage.into(),
        owner_session_id: session.into(),
        unit_id: thread.into(),
        invocation_id: mint_invocation_id().unwrap(),
        workspace_root: work.to_path_buf(),
        brief_path: work.join("brief.md"),
        brief_sha256: loom::utils::sha256_hex(brief),
        model: "gpt-6.1-terra".into(),
        effort: "xhigh".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: chrono::Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(work, &manifest, brief).unwrap();
    EventLog::open(&dir)
        .unwrap()
        .append(NativeEvent::ThreadStarted {
            thread_id: thread.into(),
        })
        .unwrap();
    dir
}
