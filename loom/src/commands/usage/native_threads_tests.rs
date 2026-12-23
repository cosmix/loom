use super::*;
use crate::test_native_seed::seed_invocation;

#[test]
fn corrupt_native_record_makes_the_scope_unavailable() {
    let root = tempfile::tempdir().unwrap();
    let dir = seed_invocation(root.path(), "stage-a", true);
    assert!(NativeThreads::load(Some(root.path())).scope_available());
    std::fs::write(dir.join("events.jsonl"), b"{\"seq\":1").unwrap();
    assert!(!NativeThreads::load(Some(root.path())).scope_available());
}

#[test]
fn native_thread_joins_the_codex_scope_threads() {
    let root = tempfile::tempdir().unwrap();
    seed_invocation(root.path(), "stage-a", true);
    let expected = crate::native_worker::index::stage_threads(root.path(), "stage-a");
    let rows = NativeThreads::load(Some(root.path())).threads;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].thread_id, "thread-n");
    assert_eq!(rows[0].stage_id, "stage-a");
    assert_eq!(rows[0].observed_at, expected[0].started_at);
}

#[test]
fn empty_root_is_available_and_missing_roots_are_unavailable() {
    let root = tempfile::tempdir().unwrap();
    let empty = NativeThreads::load(Some(root.path()));
    assert!(empty.scope_available());
    assert!(empty.threads.is_empty());
    assert!(!NativeThreads::load(None).scope_available());
    assert!(!NativeThreads::load(Some(&root.path().join("missing"))).scope_available());
}

#[cfg(unix)]
#[test]
fn unreadable_native_workers_directory_makes_scope_unavailable() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    if crate::fs::safe_read::effective_uid() == 0 {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let workers = root.path().join("native-workers");
    fs::create_dir(&workers).unwrap();
    fs::set_permissions(&workers, fs::Permissions::from_mode(0o000)).unwrap();
    let loaded = NativeThreads::load(Some(root.path()));
    fs::set_permissions(&workers, fs::Permissions::from_mode(0o700)).unwrap();

    assert!(!loaded.scope_available());
    assert_eq!(loaded.unreadable_files, 1);
}

#[test]
fn agy_usage_is_collected_per_stage_and_never_becomes_a_thread() {
    use crate::native_worker::model::{
        NativeEvent, NativeManifest, Provider, NATIVE_DEADLINE_SECS,
    };
    use crate::native_worker::store::{create_invocation, EventLog};
    use sha2::Digest;
    let root = tempfile::tempdir().unwrap();
    let manifest = NativeManifest {
        v: 1,
        stage_id: "stage-a".into(),
        unit_id: "unit-agy".into(),
        invocation_id: "inv-0123456789abcdef0123456789abcdef".into(),
        owner_session_id: "session-1".into(),
        workspace_root: root.path().to_path_buf(),
        brief_path: root.path().join("brief.md"),
        brief_sha256: hex::encode(sha2::Sha256::digest(b"brief")),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: chrono::Utc::now(),
        provider: Provider::Agy,
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(root.path(), &manifest, b"brief").unwrap();
    let mut log = EventLog::open(&dir).unwrap();
    for event in [
        NativeEvent::ThreadStarted {
            thread_id: "acp-session".into(),
        },
        NativeEvent::Usage {
            turn_id: "p1".into(),
            model: "gemini-helium".into(),
            effort: "high".into(),
            input: 1,
            cache_read: 2,
            cache_write: 3,
            output: 4,
            thought: 1,
            child: None,
        },
    ] {
        log.append(event).unwrap();
    }
    let loaded = NativeThreads::load(Some(root.path()));
    assert!(loaded.threads.is_empty());
    assert_eq!(loaded.agy_usage.len(), 1);
    assert_eq!(loaded.agy_usage[0].stage_id, "stage-a");
    assert_eq!(loaded.agy_usage[0].row.turn_id, "p1");
}
