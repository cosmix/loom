use super::*;
use crate::native_worker::model::{NativeEvent, NativeManifest};
use crate::native_worker::store::{create_invocation, EventLog};
use crate::test_native_seed::seed_invocation;
use crate::tokens::tests_fixture::Fixture;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

const STAGE: &str = "alpha";

fn log(dir: &Path, event: NativeEvent) {
    EventLog::open(dir).unwrap().append(event).unwrap();
}

fn add_child(dir: &Path, id: &str) {
    let event = NativeEvent::Child {
        id: id.into(),
        title: None,
        parent: None,
        live: true,
    };
    log(dir, event);
}

// constructed from the agy protocol draft's per-call usage, 2026-12-20; not observed
fn add_usage(dir: &Path, child: Option<&str>) {
    let event = NativeEvent::Usage {
        turn_id: "turn-1".into(),
        model: "gemini-helium".into(),
        effort: "high".into(),
        input: 6000,
        cache_read: 12_000,
        cache_write: 0,
        output: 3000,
        thought: 500,
        child: child.map(str::to_owned),
    };
    log(dir, event);
}

fn tokens(fx: &Fixture) -> Vec<ChildTokens> {
    child_tokens(&fx.work_root, Some(&fx.codex_sessions()), STAGE)
}

fn unreported(unit: &str, child: &str) -> ChildTokens {
    ChildTokens {
        unit_id: unit.into(),
        child_id: child.into(),
        reported: false,
        total: 0,
        replayed_rows: 0,
    }
}

#[test]
fn child_threads_carry_the_parent_unit_and_start() {
    let fx = Fixture::new();
    let dir = seed_invocation(&fx.work_root, STAGE, true);
    add_child(&dir, "thread-n-c");
    let agy = fx.add_agy_invocation(STAGE, Some("agy-session"));
    add_child(&agy, "agy-child");
    let units = readable_units(&fx.work_root, STAGE);
    let first_seen = units
        .iter()
        .flat_map(|unit| &unit.children)
        .find(|child| child.id == "thread-n-c")
        .unwrap()
        .first_seen;
    assert_eq!(
        child_threads_in(&units),
        [NativeThread {
            thread_id: "thread-n-c".into(),
            unit_id: "unit-1".into(),
            invocation_id: "inv-0123456789abcdef0123456789abcdef".into(),
            requested_model: "gpt-6.1-terra".into(),
            requested_effort: "xhigh".into(),
            started_at: first_seen,
        }]
    );
}

#[test]
fn an_invalid_child_id_is_skipped() {
    let fx = Fixture::new();
    let dir = seed_invocation(&fx.work_root, STAGE, true);
    add_child(&dir, "../thread");
    add_child(&dir, "thread-n-c");
    let units = readable_units(&fx.work_root, STAGE);
    let threads = child_threads_in(&units);
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].thread_id, "thread-n-c");
    assert_eq!(tokens(&fx)[0], unreported("unit-1", "../thread"));
}

#[test]
fn agy_child_usage_is_the_childs() {
    let fx = Fixture::new();
    let dir = fx.add_agy_invocation(STAGE, Some("agy-session"));
    add_child(&dir, "agy-child");
    add_usage(&dir, None);
    add_usage(&dir, Some("agy-child"));
    let expected = ChildTokens {
        reported: true,
        total: 21_000,
        ..unreported("docs-pass", "agy-child")
    };
    assert_eq!(tokens(&fx), [expected]);
}

#[test]
fn a_child_without_figures_is_not_reported() {
    let fx = Fixture::new();
    add_child(&seed_invocation(&fx.work_root, STAGE, true), "thread-n-c");
    let agy = fx.add_agy_invocation(STAGE, Some("agy-session"));
    add_child(&agy, "agy-child");
    add_usage(&agy, None);
    let mut found = tokens(&fx);
    found.sort_by(|a, b| a.unit_id.cmp(&b.unit_id));
    assert_eq!(
        found,
        [
            unreported("docs-pass", "agy-child"),
            unreported("unit-1", "thread-n-c")
        ]
    );
}

/// Agy units only: `unreported_units` reads the host's own Codex sessions for a
/// Codex child.
#[test]
fn unreported_units_counts_units_once() {
    let fx = Fixture::new();
    let silent = fx.add_agy_invocation("alpha", Some("agy-session"));
    add_child(&silent, "child-1");
    add_child(&silent, "child-2");
    seed_invocation(&fx.work_root, "alpha", true);
    let reported = fx.add_agy_invocation("beta", Some("agy-session-2"));
    add_child(&reported, "child-3");
    add_usage(&reported, Some("child-3"));
    assert_eq!(unreported_units(&fx.work_root), 1);
}

#[test]
fn a_child_journaled_twice_is_counted_once() {
    let fx = Fixture::new();
    let first = seed_invocation(&fx.work_root, STAGE, true);
    add_child(&first, "thread-n-c");
    add_child(&first, "thread-n");
    let manifest = NativeManifest {
        unit_id: "unit-2".into(),
        invocation_id: format!("inv-{}", "a".repeat(32)),
        ..readable_units(&fx.work_root, STAGE)[0].manifest.clone()
    };
    let second = create_invocation(&fx.work_root, &manifest, b"brief").unwrap();
    add_child(&second, "thread-n-c");

    let units = readable_units(&fx.work_root, STAGE);
    let claimant = units
        .iter()
        .find(|unit| unit.children.iter().any(|child| child.id == "thread-n-c"))
        .unwrap();

    // thread-n is the worker's own thread, so it is no child's.
    assert_eq!(
        tokens(&fx),
        [unreported(&claimant.manifest.unit_id, "thread-n-c")]
    );
}

fn since() -> DateTime<Utc> {
    "2026-09-04T12:00:00Z".parse().unwrap()
}

/// The first row of a rollout of `thread`; `session` is its `session_id`.
// shape of Codex 0.179.0, values constructed
fn meta(thread: &str, session: Value) -> Value {
    json!({"timestamp": "2026-09-04T12:00:00.100Z", "type": "session_meta", "payload": {
        "id": thread, "session_id": session, "cwd": "/w"}})
}

fn foreign(fx: &Fixture) -> Option<Vec<String>> {
    let children = ["thread-a-c".to_owned()];
    foreign_rollouts(Some(&fx.codex_sessions()), since(), "thread-a", &children)
}

fn add_meta(fx: &Fixture, thread: &str, session: &str) -> PathBuf {
    fx.add_rollout(thread, &format!("{}\n", meta(thread, json!(session))))
}

#[test]
fn a_rollout_of_the_tree_that_no_child_names_is_foreign() {
    let fx = Fixture::new();
    for thread in ["thread-a", "thread-a-c", "thread-x"] {
        add_meta(&fx, thread, "thread-a");
    }
    assert_eq!(foreign(&fx), Some(vec!["thread-x".to_owned()]));
}

#[test]
fn foreign_rollouts_cannot_tell_without_the_workers_own() {
    let fx = Fixture::new();
    add_meta(&fx, "thread-x", "thread-a");
    assert_eq!(foreign(&fx), None);
    fx.add_rollout("thread-a", &format!("{}\n", meta("thread-a", Value::Null)));
    assert_eq!(foreign(&fx), None);
    let mut absent = meta("thread-a", Value::Null);
    absent["payload"]
        .as_object_mut()
        .unwrap()
        .remove("session_id");
    fx.add_rollout("thread-a", &format!("{absent}\n"));
    assert_eq!(foreign(&fx), None);
}

#[test]
fn another_session_in_the_same_directory_is_not_foreign() {
    let fx = Fixture::new();
    add_meta(&fx, "thread-a", "thread-a");
    add_meta(&fx, "thread-b", "thread-b");
    assert_eq!(foreign(&fx), Some(Vec::new()));
}

#[test]
fn a_file_name_in_local_time_is_not_compared_with_since() {
    let fx = Fixture::new();
    add_meta(&fx, "thread-a", "thread-a");
    let named = |thread: &str, hours: i64| {
        let local = since() + Duration::hours(hours);
        let path = add_meta(&fx, thread, "thread-a");
        let name = format!(
            "rollout-{}-{thread}.jsonl",
            local.format("%Y-%m-%dT%H-%M-%S")
        );
        fs::rename(&path, path.with_file_name(name)).unwrap();
    };
    named("thread-behind", -11);
    named("thread-ahead", 14);
    named("thread-old", -72);
    assert_eq!(
        foreign(&fx),
        Some(vec!["thread-ahead".to_owned(), "thread-behind".to_owned()])
    );
}
