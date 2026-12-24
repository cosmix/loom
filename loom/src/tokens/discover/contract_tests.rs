//! Contracts: a missed Codex thread is looked up again within seconds, with a
//! backoff for a thread that never writes a rollout.

use super::*;
use crate::tokens::tests_fixture::{Fixture, SESSION_UUID, THREAD_ID};

const STAGE: &str = "stage";
const NOW: i64 = 1_788_523_200;

/// A stage session with one started native worker thread and an empty
/// sessions root.
fn started_thread() -> Fixture {
    let fx = Fixture::new();
    fx.add_session(STAGE, SESSION_UUID, "");
    fx.add_codex_thread(STAGE, THREAD_ID);
    fx
}

fn codex_keys(sources: &[Source]) -> Vec<String> {
    sources
        .iter()
        .filter(|source| source.key.starts_with(CODEX_PREFIX))
        .map(|source| source.key.clone())
        .collect()
}

#[test]
fn a_missed_thread_is_found_five_seconds_later() {
    let fx = started_thread();
    let root = fx.codex_sessions();
    let mut threads = BTreeMap::new();

    let first = discover(
        &fx.work_root,
        Some(&root),
        &mut threads,
        &BTreeMap::new(),
        NOW,
    )
    .unwrap();
    assert!(codex_keys(&first).is_empty(), "no rollout exists yet");

    fx.add_rollout(THREAD_ID, "{}\n");
    let second = discover(
        &fx.work_root,
        Some(&root),
        &mut threads,
        &BTreeMap::new(),
        NOW + 5,
    )
    .unwrap();

    assert_eq!(
        codex_keys(&second),
        vec![format!("codex-{THREAD_ID}")],
        "a missed thread must be looked up again 5 seconds after its first miss"
    );
}

#[test]
fn a_thread_without_a_rollout_backs_off() {
    let fx = started_thread();
    let root = fx.codex_sessions();
    let mut threads = BTreeMap::new();
    let checked_at = |threads: &BTreeMap<String, ThreadLookup>| {
        threads
            .get(THREAD_ID)
            .expect("the thread was looked up")
            .checked_at
    };

    for now in [NOW, NOW + 5, NOW + 10] {
        discover(
            &fx.work_root,
            Some(&root),
            &mut threads,
            &BTreeMap::new(),
            now,
        )
        .unwrap();
    }
    assert_eq!(
        checked_at(&threads),
        NOW + 5,
        "the second miss waits 10 seconds, so NOW + 10 walks nothing"
    );

    discover(
        &fx.work_root,
        Some(&root),
        &mut threads,
        &BTreeMap::new(),
        NOW + 15,
    )
    .unwrap();
    assert_eq!(
        checked_at(&threads),
        NOW + 15,
        "10 seconds after the second miss the thread is looked up again"
    );
}
