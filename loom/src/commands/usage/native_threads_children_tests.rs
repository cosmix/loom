use super::*;
use crate::native_worker::model::NativeEvent;
use crate::native_worker::store::EventLog;
use crate::test_native_seed::seed_invocation;

const STAGE: &str = "orders-api";

/// A work directory whose stage has the worker thread-n and one child, `child`.
fn work_with_child(child: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let dir = seed_invocation(root.path(), STAGE, true);
    let event = NativeEvent::Child {
        id: child.into(),
        title: None,
        parent: None,
        live: true,
    };
    EventLog::open(&dir).unwrap().append(event).unwrap();
    root
}

/// The index under `work`, read against the Codex root `codex`, so that no test
/// walks the host's own.
fn load(work: &Path, codex: &Path) -> NativeThreads {
    NativeThreads::load_with_codex_root(Some(work), Some(codex))
}

/// A rollout of thread-n-c under `codex/<tree>` with one row that counts.
// shape of Codex 0.179.0, values constructed
fn add_child_rollout(codex: &Path, tree: &str) {
    let day = codex.join(tree).join("2026/09/04");
    std::fs::create_dir_all(&day).unwrap();
    let at = Utc::now() + chrono::Duration::seconds(60);
    let usage = serde_json::json!({"input_tokens": 100, "cached_input_tokens": 0,
        "output_tokens": 10, "total_tokens": 110});
    let row = serde_json::json!({"timestamp": at.to_rfc3339(), "type": "event_msg",
        "payload": {"type": "token_count",
            "info": {"total_token_usage": usage, "last_token_usage": usage}}});
    let name = "rollout-2026-09-04T12-00-00-thread-n-c.jsonl";
    std::fs::write(day.join(name), format!("{row}\n")).unwrap();
}

#[test]
fn a_child_rollout_under_the_codex_root_is_reported() {
    for tree in ["sessions", "archived_sessions"] {
        let root = work_with_child("thread-n-c");
        let codex = tempfile::tempdir().unwrap();
        add_child_rollout(codex.path(), tree);
        let loaded = load(root.path(), codex.path());
        assert!(loaded.unreported_children.is_empty(), "{tree}");
    }
}

#[test]
fn a_journaled_child_joins_the_index() {
    let root = work_with_child("thread-n-c");
    let units = children::readable_units(root.path(), STAGE);
    let first_seen = units[0].children[0].first_seen;

    let codex = tempfile::tempdir().unwrap();
    let loaded = load(root.path(), codex.path());

    let threads: Vec<_> = loaded
        .threads
        .iter()
        .map(|thread| (thread.thread_id.as_str(), thread.not_before))
        .collect();
    assert_eq!(
        threads,
        [("thread-n", None), ("thread-n-c", Some(first_seen))]
    );
    assert_eq!(loaded.threads[1].observed_at, first_seen);
    assert_eq!(loaded.threads[1].stage_id, STAGE);
}

#[test]
fn an_unreported_child_is_counted() {
    // The second id names no thread, and is Codex's all the same.
    for child in ["thread-n-c-unreported", "../thread"] {
        let root = work_with_child(child);
        let codex = tempfile::tempdir().unwrap();
        let loaded = load(root.path(), codex.path());
        let one = UnreportedChildren { codex: 1, agy: 0 };
        assert_eq!(
            loaded.unreported_children,
            BTreeMap::from([(STAGE.to_owned(), one)])
        );
        assert_eq!(loaded.unreported_in(None), one);
        let other = HashSet::from(["other".to_owned()]);
        assert_eq!(
            loaded.unreported_in(Some(&other)),
            UnreportedChildren::default()
        );
    }
}

#[test]
fn a_worker_without_children_has_no_count() {
    let root = tempfile::tempdir().unwrap();
    seed_invocation(root.path(), STAGE, true);
    let codex = tempfile::tempdir().unwrap();
    let loaded = load(root.path(), codex.path());
    assert!(loaded.unreported_children.is_empty());
    assert_eq!(loaded.stages, [STAGE]);
}
