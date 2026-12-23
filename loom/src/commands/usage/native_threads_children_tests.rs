use super::*;
use crate::native_worker::model::{NativeEvent, Outcome};
use crate::native_worker::store::{invocation_dir, EventLog};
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
    load_counting(
        work,
        codex,
        ProviderSelection::All,
        DateTime::<Utc>::MIN_UTC,
    )
}

fn load_counting(
    work: &Path,
    codex: &Path,
    selection: ProviderSelection,
    since: DateTime<Utc>,
) -> NativeThreads {
    let range = TimeRange { since, until: None };
    let count = CountScope::new(selection, range, None);
    NativeThreads::load_with_codex_root(Some(work), Some(codex), &count)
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

#[test]
fn a_child_outside_the_report_is_not_counted() {
    let root = work_with_child("thread-n-c");
    let before = Utc::now() - chrono::Duration::hours(1);
    end_invocation(root.path());
    let codex = tempfile::tempdir().unwrap();
    let later = Utc::now() + chrono::Duration::hours(1);
    for (selection, since, until) in [
        (ProviderSelection::Claude, DateTime::<Utc>::MIN_UTC, None),
        (ProviderSelection::Agy, DateTime::<Utc>::MIN_UTC, None),
        (ProviderSelection::All, later, None),
        (
            ProviderSelection::All,
            DateTime::<Utc>::MIN_UTC,
            Some(before),
        ),
    ] {
        let range = TimeRange { since, until };
        let count = CountScope::new(selection, range, None);
        let loaded =
            NativeThreads::load_with_codex_root(Some(root.path()), Some(codex.path()), &count);
        assert!(loaded.unreported_children.is_empty(), "{since} {until:?}");
        assert_eq!(loaded.threads.len(), 2, "{since} {until:?}");
    }
}

fn end_invocation(work: &Path) {
    let dir = invocation_dir(work, STAGE, "inv-0123456789abcdef0123456789abcdef");
    let event = NativeEvent::Terminal {
        outcome: Outcome::Succeeded,
        reason: "done".into(),
    };
    EventLog::open(&dir).unwrap().append(event).unwrap();
}

/// The child began before the range: it is missing from `--since` all the same
/// when its invocation ended inside the range, or has not ended.
#[test]
fn a_child_that_began_before_the_range_and_ran_into_it_is_counted() {
    for ended in [false, true] {
        let root = work_with_child("thread-n-c");
        std::thread::sleep(std::time::Duration::from_millis(5));
        let since = Utc::now();
        if ended {
            std::thread::sleep(std::time::Duration::from_millis(5));
            end_invocation(root.path());
        }
        let codex = tempfile::tempdir().unwrap();
        let loaded = load_counting(root.path(), codex.path(), ProviderSelection::All, since);
        let one = UnreportedChildren { codex: 1, agy: 0 };
        assert_eq!(loaded.unreported_in(None), one, "ended: {ended}");
    }
}
