//! Contracts of stage native-subagent-tokens; written by its contract writer.

use super::children::{child_tokens, foreign_rollouts, ChildTokens};
use super::discover::{discover, Source};
use super::model::{AgentKind, TokenUsage};
use super::tests_fixture::{append, body, codex_count, stage, Fixture};
use crate::native_worker::model::{NativeEvent, NativeManifest, Provider, NATIVE_DEADLINE_SECS};
use crate::native_worker::store::{create_invocation, EventLog};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const CHILD: &str = "thread-a-c";
/// The child's start: a non-zero millisecond part, so a replayed row can share its second.
const CHILD_START: &str = "2026-09-04T12:00:00.900Z";

fn at(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text)
        .expect("rfc3339")
        .with_timezone(&Utc)
}

/// A session of `stage` and a Codex invocation of unit `unit` whose journal
/// names `thread`. `tag` makes the invocation and session ids distinct.
fn seed_worker(fixture: &Fixture, stage: &str, unit: &str, tag: char, thread: &str) -> PathBuf {
    let session = format!("0{tag}000000-0000-4000-8000-000000000000");
    fixture.add_session(stage, &session, "");
    let manifest = NativeManifest {
        v: 1,
        stage_id: stage.into(),
        unit_id: unit.into(),
        invocation_id: format!("inv-{}", tag.to_string().repeat(32)),
        owner_session_id: "session-1".into(),
        workspace_root: fixture.work_root.clone(),
        brief_path: fixture.work_root.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gpt-6.1-terra".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: Provider::Codex,
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(&fixture.work_root, &manifest, b"brief").expect("invocation");
    let thread_id = thread.to_owned();
    EventLog::open(&dir)
        .expect("journal")
        .append(NativeEvent::ThreadStarted { thread_id })
        .expect("ThreadStarted");
    dir
}

/// Journals `child`, then dates every record so far to `when`.
fn journal_child(dir: &Path, child: &str, when: &str) {
    let event = NativeEvent::Child {
        id: child.to_owned(),
        title: None,
        parent: None,
        live: true,
    };
    EventLog::open(dir)
        .expect("journal")
        .append(event)
        .expect("Child");
    let path = dir.join("events.jsonl");
    let dated: Vec<String> = fs::read_to_string(&path)
        .expect("read journal")
        .lines()
        .map(|line| {
            let mut record: Value = serde_json::from_str(line).expect("record");
            record["at"] = json!(when);
            record.to_string()
        })
        .collect();
    fs::write(&path, body(&dated)).expect("date journal");
}

/// A `token_count` row of `[input, cached_input, output]` stamped `when`.
fn count_at(when: &str, totals: [u64; 3]) -> String {
    let stamp = at(when).to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut row: Value = serde_json::from_str(&codex_count(0, totals)).expect("row");
    row["timestamp"] = json!(stamp);
    row.to_string()
}

/// A `session_meta` row of thread `id` with `extra` merged into its payload.
fn session_meta(id: &str, extra: Value) -> String {
    let mut payload = json!({"id": id, "cwd": "/home/user/project"});
    for (key, value) in extra.as_object().expect("object") {
        payload[key.as_str()] = value.clone();
    }
    json!({"timestamp": CHILD_START, "type": "session_meta", "payload": payload}).to_string()
}

fn discovered(fixture: &Fixture) -> BTreeSet<(String, String, String)> {
    let sessions = fixture.codex_sessions();
    let now = at(CHILD_START).timestamp();
    let sources: Vec<Source> = discover(
        &fixture.work_root,
        Some(&sessions),
        &mut BTreeMap::new(),
        &BTreeMap::new(),
        now,
    )
    .expect("discover");
    sources
        .into_iter()
        .filter(|source| source.kind == AgentKind::Codex)
        .map(|source| {
            let unit = source.unit.map(|unit| unit.unit_id).unwrap_or_default();
            (source.key, source.stage_id, unit)
        })
        .collect()
}

#[test]
fn second_workers_rollout_never_counted() {
    let fixture = Fixture::new();
    let first = seed_worker(&fixture, "stage-a", "unit-alpha", 'a', "thread-a");
    journal_child(&first, CHILD, CHILD_START);
    seed_worker(&fixture, "stage-b", "unit-bravo", 'b', "thread-b");
    for thread in ["thread-a", CHILD, "thread-b", "thread-x"] {
        let row = count_at("2026-09-04T12:00:05.000Z", [100, 0, 10]);
        fixture.add_rollout(thread, &body(&[session_meta(thread, json!({})), row]));
    }

    let expected: BTreeSet<(String, String, String)> = [
        ("codex-thread-a", "stage-a", "unit-alpha"),
        ("codex-thread-a-c", "stage-a", "unit-alpha"),
        ("codex-thread-b", "stage-b", "unit-bravo"),
    ]
    .into_iter()
    .map(|(key, stage, unit)| (key.into(), stage.into(), unit.into()))
    .collect();
    assert_eq!(discovered(&fixture), expected);
}

/// A worker with one child, and the child's rollout holding `rows` after its first row.
fn forked_child(rows: &[String]) -> (Fixture, PathBuf) {
    let fixture = Fixture::new();
    let dir = seed_worker(&fixture, "stage-a", "unit-alpha", 'a', "thread-a");
    journal_child(&dir, CHILD, CHILD_START);
    let origin = json!({"session_id": "thread-a", "forked_from_id": "thread-a"});
    let mut lines = vec![session_meta(CHILD, origin)];
    lines.extend_from_slice(rows);
    let rollout = fixture.add_rollout(CHILD, &body(&lines));
    (fixture, rollout)
}

/// The parent's cumulative totals a fork replays; the last one is 1 ms before the start.
fn replay() -> [String; 2] {
    // constructed: no observed version replays totals
    [
        count_at("2026-09-04T12:00:00.100Z", [1000, 400, 200]),
        count_at("2026-09-04T12:00:00.899Z", [1500, 600, 300]),
    ]
}

/// The child's own first row: growth of input 400 (250 of it cached) and output 120.
fn own_row() -> String {
    count_at("2026-09-04T12:00:05.900Z", [1900, 850, 420])
}

fn assert_child(fixture: &Fixture, reported: bool, total: u64, replayed_rows: usize) {
    let sessions = fixture.codex_sessions();
    let found = child_tokens(&fixture.work_root, Some(&sessions), "stage-a");
    let expected = ChildTokens {
        unit_id: "unit-alpha".into(),
        child_id: CHILD.into(),
        reported,
        total,
        replayed_rows,
    };
    assert_eq!(found, vec![expected]);
}

/// What one live pass holds for the stage, whose only rollout is the child's (a
/// published agent id is shortened, so it cannot name the child). It runs on a new
/// thread, which has no pass memo, so the checkpoint is read back from disk.
fn live_usage(fixture: &Fixture) -> TokenUsage {
    let now = at(CHILD_START).timestamp() + 60;
    let flow =
        std::thread::scope(|scope| scope.spawn(|| fixture.scan(now)).join()).expect("scan thread");
    stage(&flow, "stage-a").total
}

fn own_growth() -> TokenUsage {
    TokenUsage {
        input: 150,
        cache_write: 0,
        cache_read: 250,
        output: 120,
    }
}

#[test]
fn forked_child_replay_not_counted() {
    let [first, last] = replay();
    let (fixture, rollout) = forked_child(&[first]);
    assert_child(&fixture, false, 0, 1);
    assert_eq!(live_usage(&fixture), TokenUsage::default());

    // The rest of the replay is read by a pass resumed from the checkpoint.
    append(&rollout, &body(&[last]));
    assert_child(&fixture, false, 0, 2);
    assert_eq!(live_usage(&fixture), TokenUsage::default());

    append(&rollout, &body(&[own_row()]));
    assert_child(&fixture, true, 520, 2);
    assert_eq!(live_usage(&fixture), own_growth());
    assert_eq!(live_usage(&fixture), own_growth());

    let [first, last] = replay();
    let (whole, _) = forked_child(&[first, last, own_row()]);
    assert_child(&whole, true, 520, 2);
    assert_eq!(live_usage(&whole), own_growth());
}

/// Rollouts of the worker (first row payload `own`, when given), of its
/// journalled child, of a third thread of the same tree and of another session.
fn tree(own: Option<Value>) -> Fixture {
    let fixture = Fixture::new();
    let member = || json!({"session_id": "thread-a"});
    if let Some(own) = own {
        fixture.add_rollout("thread-a", &body(&[session_meta("thread-a", own)]));
    }
    for thread in [CHILD, "thread-x"] {
        fixture.add_rollout(thread, &body(&[session_meta(thread, member())]));
    }
    let other = session_meta("thread-other", json!({"session_id": "thread-other"}));
    fixture.add_rollout("thread-other", &body(&[other]));
    fixture
}

fn foreign(fixture: &Fixture) -> Option<Vec<String>> {
    let sessions = fixture.codex_sessions();
    // Eleven hours after the time in the rollout file names, which is local time.
    let since = at("2026-09-04T23:00:00Z");
    assert_eq!(since - at("2026-09-04T12:00:00Z"), Duration::hours(11));
    foreign_rollouts(Some(&sessions), since, "thread-a", &[CHILD.to_owned()])
}

#[test]
fn a_rollout_no_child_names_is_foreign_and_unknown_is_none() {
    let complete = tree(Some(json!({"session_id": "thread-a"})));
    assert_eq!(foreign(&complete), Some(vec!["thread-x".to_owned()]));

    assert_eq!(foreign(&tree(None)), None, "no rollout of the worker");
    let unnamed = tree(Some(json!({})));
    assert_eq!(foreign(&unnamed), None, "session_id absent");
    let null = tree(Some(json!({"session_id": null})));
    assert_eq!(foreign(&null), None, "session_id null");
}
