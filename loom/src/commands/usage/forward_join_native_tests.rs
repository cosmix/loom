use super::*;
use crate::test_native_seed::seed_invocation;

#[test]
fn corrupt_native_record_makes_the_scope_unavailable() {
    let root = tempfile::tempdir().unwrap();
    let dir = seed_invocation(root.path(), "stage-a", true);
    assert!(ForwardJoin::load(Some(root.path())).scope_available());
    std::fs::write(dir.join("events.jsonl"), b"{\"seq\":1").unwrap();
    assert!(!ForwardJoin::load(Some(root.path())).scope_available());
}

#[test]
fn native_thread_joins_the_codex_scope_threads() {
    let root = tempfile::tempdir().unwrap();
    seed_invocation(root.path(), "stage-a", true);
    let expected = crate::native_worker::index::stage_threads(root.path(), "stage-a");
    let join = ForwardJoin::load(Some(root.path()));
    let rows = join.receipt_threads();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].thread_id.as_deref(), Some("thread-n"));
    assert_eq!(rows[0].stage_id, "stage-a");
    assert_eq!(rows[0].observed_at, expected[0].started_at);
}

#[test]
fn root_without_native_workers_adds_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert!(ForwardJoin::load(Some(root.path()))
        .receipt_threads()
        .is_empty());
    assert!(ForwardJoin::load(None).receipt_threads().is_empty());
}
