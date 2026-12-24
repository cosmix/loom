use super::{
    discover, rollout_thread_id, Source, ThreadLookup, MISS_RETRY_BASE_SECS, MISS_RETRY_MAX_SECS,
};
use crate::fs::session_files::save_session;
use crate::fs::work_dir::WorkDir;
use crate::models::session::Session;
use crate::tokens::model::AgentKind;
use crate::tokens::tests_fixture::{append, Fixture, SESSION_UUID, THREAD_ID};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const NOW: i64 = 1_788_523_200;
const AGENT: &str = "a04baa183f888b773";

fn sources(fx: &Fixture, threads: &mut BTreeMap<String, ThreadLookup>, now: i64) -> Vec<Source> {
    discover(
        &fx.work_root,
        Some(&fx.codex_sessions()),
        threads,
        &BTreeMap::new(),
        now,
    )
    .expect("discover")
}

fn keys(sources: &[Source]) -> Vec<(&str, &str)> {
    sources
        .iter()
        .map(|s| (s.stage_id.as_str(), s.key.as_str()))
        .collect()
}

#[test]
fn work_dir_resolves_back_to_the_work_root() {
    let fx = Fixture::new();

    let work_dir = WorkDir::new(&fx.work_root).expect("work dir");

    assert_eq!(work_dir.root(), fx.work_root);
}

#[test]
fn every_session_of_a_handed_off_stage_counts() {
    let fx = Fixture::new();
    fx.add_session("alpha", SESSION_UUID, "");
    fx.add_session("alpha", "02ed9f4c-608e-4e2c-8edf-05d26adcd4d6", "");

    let found = sources(&fx, &mut BTreeMap::new(), NOW);

    let mut found = keys(&found);
    found.sort();
    let expected = [
        ("alpha", "main-01ed9f4c-608e-4e2c-8edf-05d26adcd4d6"),
        ("alpha", "main-02ed9f4c-608e-4e2c-8edf-05d26adcd4d6"),
    ];
    assert_eq!(found, expected);
}

#[test]
fn subagents_are_listed_and_unsafe_names_skipped() {
    let fx = Fixture::new();
    fx.add_session("alpha", SESSION_UUID, "");
    fx.add_subagent(SESSION_UUID, &format!("agent-{AGENT}.jsonl"), "");
    fx.add_subagent(SESSION_UUID, "agent-.hidden.jsonl", "");
    fx.add_subagent(SESSION_UUID, "agent-a b.jsonl", "");
    let row = json!({"agent_id": AGENT, "agent_type": "loom-software-engineer",
        "stage_id": "alpha", "parent_session_id": SESSION_UUID,
        "loom_session_id": "session-1", "ts": "2026-10-14T08:00:00.000Z"});
    let ledger = fx.work_root.join("subagents").join("alpha");
    fs::create_dir_all(&ledger).expect("ledger dir");
    append(&ledger.join("starts.jsonl"), &format!("{row}\n"));

    let found = sources(&fx, &mut BTreeMap::new(), NOW);

    let subagents: Vec<_> = found
        .iter()
        .filter(|s| s.kind == AgentKind::Subagent)
        .collect();
    assert_eq!(subagents.len(), 1, "{found:?}");
    assert_eq!(subagents[0].key, AGENT);
    assert_eq!(
        subagents[0].agent_type.as_deref(),
        Some("loom-software-engineer")
    );
}

#[test]
fn sessions_without_transcript_or_safe_stage_are_skipped() {
    let fx = Fixture::new();
    fx.add_session("../escape", SESSION_UUID, "");
    let mut bare = Session::new();
    bare.stage_id = Some("beta".into());
    save_session(&bare, &fx.work_root).expect("save session");

    assert!(sources(&fx, &mut BTreeMap::new(), NOW).is_empty());
}

#[test]
fn one_transcript_named_twice_is_one_source() {
    let fx = Fixture::new();
    fx.add_session("alpha", SESSION_UUID, "");
    fx.add_session("alpha", SESSION_UUID, "");

    assert_eq!(sources(&fx, &mut BTreeMap::new(), NOW).len(), 1);
}

/// A stage session with one native worker thread and no rollout yet.
fn thread_without_rollout() -> Fixture {
    let fx = Fixture::new();
    fx.add_session("alpha", SESSION_UUID, "");
    fx.add_codex_thread("alpha", THREAD_ID);
    fx
}

fn write_rollout(fx: &Fixture) -> PathBuf {
    let dir = fx.codex_sessions().join("2026/10/14");
    fs::create_dir_all(&dir).expect("rollout dir");
    let rollout = dir.join(format!("rollout-2026-10-14T10-58-07-{THREAD_ID}.jsonl"));
    fs::write(&rollout, "").expect("rollout");
    rollout
}

#[test]
fn the_retry_delay_doubles_up_to_the_cap() {
    let fx = thread_without_rollout();
    let mut threads = BTreeMap::new();
    sources(&fx, &mut threads, NOW);
    let mut now = NOW;

    for (misses, delay) in (1..).zip([5, 10, 20, 40, 60, 60]) {
        sources(&fx, &mut threads, now + delay - 1);
        assert_eq!(threads[THREAD_ID].checked_at, now, "not due before {delay}");
        now += delay;
        sources(&fx, &mut threads, now);
        assert_eq!(threads[THREAD_ID].checked_at, now, "due at {delay}");
        assert_eq!(threads[THREAD_ID].misses, misses + 1);
    }
}

#[test]
fn a_rollout_found_on_a_retry_is_one_source_and_clears_the_misses() {
    let fx = thread_without_rollout();
    let mut threads = BTreeMap::new();
    assert_eq!(sources(&fx, &mut threads, NOW).len(), 1);
    assert_eq!(threads[THREAD_ID].rollout, None);
    let rollout = write_rollout(&fx);

    let found = sources(&fx, &mut threads, NOW + MISS_RETRY_BASE_SECS);

    let codex: Vec<_> = found
        .iter()
        .filter(|s| s.kind == AgentKind::Codex)
        .collect();
    assert_eq!(codex.len(), 1);
    assert_eq!(codex[0].key, format!("codex-{THREAD_ID}"));
    assert_eq!(codex[0].path, rollout.to_str().expect("utf-8"));
    assert_eq!(threads[THREAD_ID].misses, 0);
}

#[test]
fn planted_lookup_values_neither_panic_nor_disable_the_retry() {
    let fx = thread_without_rollout();
    write_rollout(&fx);

    for (checked_at, misses, due) in [
        (i64::MIN, u32::MAX, true),
        (NOW - MISS_RETRY_MAX_SECS, u32::MAX, true),
        (NOW - MISS_RETRY_MAX_SECS + 1, u32::MAX, false),
        (i64::MAX, 0, true),
    ] {
        let lookup = ThreadLookup {
            rollout: None,
            checked_at,
            misses,
        };
        let mut threads = BTreeMap::from([(THREAD_ID.to_owned(), lookup)]);

        let found = sources(&fx, &mut threads, NOW);

        assert_eq!(
            found.iter().any(|s| s.kind == AgentKind::Codex),
            due,
            "checked_at {checked_at}, misses {misses}"
        );
    }
}

#[test]
fn a_short_id_equal_to_the_last_segment_does_not_resolve_to_another_threads_rollout() {
    let fx = Fixture::new();
    fx.add_session("alpha", SESSION_UUID, "");
    let short = THREAD_ID.rsplit('-').next().expect("last segment");
    fx.add_codex_thread("alpha", short);
    let dir = fx.codex_sessions().join("2026/10/14");
    fs::create_dir_all(&dir).expect("rollout dir");
    let rollout = dir.join(format!("rollout-2026-10-14T10-58-07-{THREAD_ID}.jsonl"));
    fs::write(&rollout, "").expect("rollout");
    let mut threads = BTreeMap::new();

    let found = sources(&fx, &mut threads, NOW);

    assert!(
        found.iter().all(|s| s.kind != AgentKind::Codex),
        "{found:?}"
    );
    assert_eq!(threads[short].rollout, None);
}

#[test]
fn rollout_thread_id_requires_the_timestamped_rollout_name() {
    fn id(name: &str) -> Option<&str> {
        rollout_thread_id(Path::new(name))
    }

    let full = format!("rollout-2026-10-14T10-58-07-{THREAD_ID}.jsonl");
    assert_eq!(id(&full), Some(THREAD_ID));
    assert_eq!(id("rollout-2026-10-14T10-58-07-abc.jsonl"), Some("abc"));
    assert_eq!(id(&format!("rollout-{THREAD_ID}.jsonl")), None);
    assert_eq!(
        id(&format!("session-2026-10-14T10-58-07-{THREAD_ID}.jsonl")),
        None
    );
    assert_eq!(id("rollout-2026-10-14T10-58-07-abc.json"), None);
    assert_eq!(id("rollout-2026-10-14T10-58-07.jsonl"), None);
    assert_eq!(id("rollout-2026-10-14T10-58-07-.jsonl"), None);
}

const OTHER_THREAD: &str = "02a1396b-2aa4-7d93-9e18-d54685ff45df";

/// A second stage with its own native worker thread and no rollout.
fn add_other_thread(fx: &Fixture) {
    fx.add_session("beta", "02ed9f4c-608e-4e2c-8edf-05d26adcd4d6", "");
    fx.add_codex_thread("beta", OTHER_THREAD);
}

#[test]
fn one_walk_looks_up_every_threadless_rollout_and_aligns_their_schedules() {
    let fx = thread_without_rollout();
    let mut threads = BTreeMap::new();
    sources(&fx, &mut threads, NOW);
    add_other_thread(&fx);
    let rollout = write_rollout(&fx);

    let found = sources(&fx, &mut threads, NOW + 3);

    // The new thread triggered the walk; the not-yet-due one was looked up too.
    assert_eq!(threads[THREAD_ID].rollout.as_deref(), rollout.to_str());
    assert!(found.iter().any(|s| s.key == format!("codex-{THREAD_ID}")));
    assert_eq!(threads[OTHER_THREAD].checked_at, NOW + 3);
}

#[test]
fn threads_first_missed_on_different_ticks_share_one_schedule_after_a_walk() {
    let fx = thread_without_rollout();
    let mut threads = BTreeMap::new();
    sources(&fx, &mut threads, NOW);
    add_other_thread(&fx);
    sources(&fx, &mut threads, NOW + 3);
    assert_eq!(threads[THREAD_ID].checked_at, NOW + 3);
    assert_eq!(threads[THREAD_ID].misses, 2);

    sources(&fx, &mut threads, NOW + 3 + 4);
    assert_eq!(threads[THREAD_ID].checked_at, NOW + 3, "not due: no walk");
    assert_eq!(threads[OTHER_THREAD].checked_at, NOW + 3);
}

#[test]
#[serial_test::serial]
fn the_default_root_walks_sessions_then_archived_sessions() {
    let fx = thread_without_rollout();
    add_other_thread(&fx);
    let home = crate::fs::permissions::scratch_home::ScratchHome::set();
    let live = home.path().join(".codex/sessions/2026/10/14");
    let archived = home.path().join(".codex/archived_sessions/2026/10/14");
    fs::create_dir_all(&live).expect("live");
    fs::create_dir_all(&archived).expect("archived");
    let live_rollout = live.join(format!("rollout-2026-10-14T10-58-07-{THREAD_ID}.jsonl"));
    let both = archived.join(format!("rollout-2026-10-14T10-58-07-{THREAD_ID}.jsonl"));
    let only = archived.join(format!("rollout-2026-10-14T10-58-07-{OTHER_THREAD}.jsonl"));
    for path in [&live_rollout, &both, &only] {
        fs::write(path, "").expect("rollout");
    }

    let mut threads = BTreeMap::new();
    discover(&fx.work_root, None, &mut threads, &BTreeMap::new(), NOW).expect("discover");
    assert_eq!(threads[THREAD_ID].rollout.as_deref(), live_rollout.to_str());
    assert_eq!(threads[OTHER_THREAD].rollout.as_deref(), only.to_str());
}
