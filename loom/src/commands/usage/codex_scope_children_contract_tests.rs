//! Contract of stage native-subagent-tokens: a journaled child's rows count, its replay does not.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use super::codex_provider::normalize_unclassified;
use super::codex_scope::{apply, CodexScope};
use super::native_threads::NativeThreads;
use super::time_range::TimeRange;
use crate::native_worker::model::NativeEvent;
use crate::native_worker::store::EventLog;

const STAGE: &str = "orders-api";
// The non-zero millisecond part separates a whole-second cutoff from an exact one.
const CHILD_START: &str = "2026-09-12T12:00:00.900Z";

/// Journals one worker thread and its child, both stamped at `CHILD_START`.
fn journal_parent_and_child(work: &Path) {
    let dir = crate::test_native_seed::seed_invocation(work, STAGE, false);
    let mut log = EventLog::open(&dir).unwrap();
    log.append(NativeEvent::ThreadStarted {
        thread_id: "thread-a".into(),
    })
    .unwrap();
    log.append(NativeEvent::Child {
        id: "thread-a-c".into(),
        title: None,
        parent: None,
        live: true,
    })
    .unwrap();
    drop(log);
    let path = dir.join("events.jsonl");
    let mut lines = String::new();
    for line in fs::read_to_string(&path).unwrap().lines() {
        let mut record: Value = serde_json::from_str(line).unwrap();
        record["at"] = json!(CHILD_START);
        lines.push_str(&format!("{record}\n"));
    }
    fs::write(&path, lines).unwrap();
}

fn meta(payload: Value) -> Value {
    json!({"type": "session_meta", "payload": payload})
}

fn usage(id: &str, timestamp: &str) -> Value {
    json!({
        "timestamp": timestamp,
        "type": "token_usage_record",
        "payload": {
            "response_id": id,
            "model": "gpt-codex",
            "usage": {"input_tokens": 100, "cached_input_tokens": 40, "output_tokens": 20}
        }
    })
}

fn rollout(root: &Path, name: &str, lines: &[Value]) -> PathBuf {
    let path = root.join(format!("{name}.jsonl"));
    let content: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(&path, content).unwrap();
    path
}

/// The parent's rollout, the forked child's and one of a thread no journal names.
fn rollouts(root: &Path) -> [PathBuf; 3] {
    let parent = [
        meta(json!({"id": "thread-a"})),
        usage("parent-1", "2026-09-12T11:59:00.000Z"),
        usage("parent-2", "2026-09-12T12:05:00.000Z"),
    ];
    let child = [
        meta(json!({"id": "thread-a-c", "session_id": "thread-a", "forked_from_id": "thread-a"})),
        meta(json!({"id": "thread-a"})),
        // constructed: no observed version replays figures
        usage("replay-1", "2026-09-12T11:59:00.000Z"),
        // constructed: no observed version replays figures
        usage("replay-2", "2026-09-12T12:00:00.899Z"),
        usage("child-1", "2026-09-12T12:00:00.901Z"),
        usage("child-2", "2026-09-12T12:03:00.000Z"),
    ];
    let unnamed = [
        meta(json!({"id": "thread-x"})),
        usage("other-1", "2026-09-12T11:00:00.000Z"),
        usage("other-2", "2026-09-12T12:04:00.000Z"),
    ];
    [
        rollout(root, "parent", &parent),
        rollout(root, "child", &child),
        rollout(root, "unnamed", &unnamed),
    ]
}

#[test]
fn scoped_usage_keeps_child_rows_drops_replay() {
    let work = crate::test_private_dirs::private_tempdir();
    let store = crate::test_private_dirs::private_tempdir();
    journal_parent_and_child(work.path());
    let files = rollouts(store.path());
    let range = TimeRange {
        since: "2026-09-12T00:00:00Z".parse::<DateTime<Utc>>().unwrap(),
        until: None,
    };
    let index = NativeThreads::load(Some(work.path()));
    assert!(index.scope_available());
    let stages = HashSet::from([STAGE.to_owned()]);
    let scope = CodexScope::for_selection(false, &index, &range, Some(&stages));

    let mut rows = normalize_unclassified(&files, &range, &scope).rows;
    let outcome = apply(&scope, &mut rows);

    let mut kept: Vec<(Option<&str>, Option<&str>)> = rows
        .iter()
        .map(|row| (row.codex_thread_id.as_deref(), row.request_id.as_deref()))
        .collect();
    kept.sort_unstable();
    let expected = [
        ("thread-a", "parent-1"),
        ("thread-a", "parent-2"),
        ("thread-a-c", "child-1"),
        ("thread-a-c", "child-2"),
    ]
    .map(|(thread, id)| (Some(thread), Some(id)));
    assert_eq!(kept, expected);
    assert_eq!(outcome.foreign_rows, 2, "only thread-x rows are foreign");
    assert!(!outcome.unavailable);
}
