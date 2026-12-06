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
