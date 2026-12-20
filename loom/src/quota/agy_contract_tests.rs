//! Contract: agy is a third quota provider. Its usage output is parsed by
//! bucket id, a failed call fails the poll, the poller caches it and keeps
//! its history, the snapshot key is optional, and a stopped poll publishes
//! nothing.

use super::agy::parse_usage;
use super::history::record_successful_observation;
use super::poller::{apply_agy_poll, poll_agy_with, ProviderState};
use super::{
    cache, read_history, read_snapshot, ProviderQuota, QuotaSnapshot, QuotaWindow, WindowKind,
};
use crate::agy::AgyLane;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::tempdir;

const NOW: i64 = 1_797_620_000;

const SAMPLE: &str = r#"{"conversation_id":"c1","status":"SUCCESS","response":"","duration_seconds":2.7,"num_turns":0,"usage":{},"command":{"name":"usage","data":{"description":"Quota","groups":[{"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.5,"reset_time":"2026-12-19T07:10:03Z"},{"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1}]},{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.9880104660987854,"reset_time":"2026-12-25T18:24:14Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.956829845905304,"reset_time":"2026-12-18T23:24:14Z"}]}]}}}"#;

fn real_now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn reading(observed_at: i64, used_percent: f64) -> ProviderQuota {
    ProviderQuota {
        observed_at,
        windows: vec![QuotaWindow {
            kind: WindowKind::FiveHour,
            used_percent,
            resets_at: Some(observed_at + 3_600),
        }],
        plan: None,
        error: None,
    }
}

fn native_lane() -> AgyLane {
    AgyLane::Native
}

fn read_until_stopped(
    _now: i64,
    shutdown: &Arc<AtomicBool>,
) -> anyhow::Result<Option<ProviderQuota>> {
    while !shutdown.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(None)
}

fn read_stopped_with_error(
    _now: i64,
    shutdown: &Arc<AtomicBool>,
) -> anyhow::Result<Option<ProviderQuota>> {
    shutdown.store(true, Ordering::SeqCst);
    Err(anyhow::anyhow!("agy exited"))
}

#[test]
fn agy_buckets_are_matched_by_id() {
    let quota = parse_usage(SAMPLE, NOW).expect("the real agy sample parses");
    assert_eq!(
        quota.windows.len(),
        2,
        "exactly the two gemini windows: {quota:?}"
    );
    let five = &quota.windows[0];
    assert_eq!(five.kind, WindowKind::FiveHour);
    assert!(
        (five.used_percent - 4.3170154094696).abs() < 1e-9,
        "five-hour used {} is not the gemini-5h bucket",
        five.used_percent
    );
    assert_eq!(five.resets_at, Some(1_797_636_254));
    let seven = &quota.windows[1];
    assert_eq!(seven.kind, WindowKind::SevenDay);
    assert!(
        (seven.used_percent - 1.19895339012146).abs() < 1e-9,
        "seven-day used {} is not the gemini-weekly bucket",
        seven.used_percent
    );
    assert_eq!(seven.resets_at, Some(1_798_223_054));
    assert_eq!(quota.observed_at, NOW);
    assert_eq!(quota.plan, None);
    assert_eq!(quota.error, None);
}

#[test]
fn agy_full_bucket_has_no_reset() {
    let json = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-5h","window":"5h","remaining_fraction":1},{"id":"gemini-weekly","window":"weekly","remaining_fraction":0.25,"reset_time":"not a time"}]}]}}}"#;
    let quota = parse_usage(json, NOW).expect("a full bucket and a bad reset time still parse");
    assert_eq!(quota.windows.len(), 2, "{quota:?}");
    assert_eq!(quota.windows[0].kind, WindowKind::FiveHour);
    assert_eq!(quota.windows[0].used_percent, 0.0);
    assert_eq!(quota.windows[0].resets_at, None);
    assert_eq!(quota.windows[1].kind, WindowKind::SevenDay);
    assert_eq!(quota.windows[1].used_percent, 75.0);
    assert_eq!(quota.windows[1].resets_at, None);
}

#[test]
fn agy_error_output_fails_the_poll() {
    let failures = [
        r#"{"status":"ERROR","response":"quota service unavailable"}"#,
        "not json",
        r#"{"status":"SUCCESS","command":{"name":"usage","data":{}}}"#,
    ];
    for output in failures {
        assert!(
            parse_usage(output, NOW).is_err(),
            "agy output {output:?} must fail the poll"
        );
    }
}

#[test]
fn agy_poll_writes_cache_and_history() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let quota = reading(real_now() - 5, 30.0);
    apply_agy_poll(root, &mut ProviderState::new(), Some(Ok(quota.clone())));
    assert_eq!(
        read_snapshot(root).agy,
        Some(quota),
        "the poll caches the agy reading"
    );
    assert_eq!(
        read_history(root, "agy", 0, None).points.len(),
        1,
        "the poll records one agy history row"
    );

    apply_agy_poll(root, &mut ProviderState::new(), None);
    assert!(
        read_snapshot(root).agy.is_none(),
        "an unavailable agy lane clears the cached reading"
    );
}

#[test]
fn agy_history_is_kept() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let now = real_now();
    let providers = [("claude", 30), ("codex", 20), ("agy", 10)];
    for (provider, ago) in providers {
        record_successful_observation(root, provider, &reading(now - ago, 40.0))
            .unwrap_or_else(|e| panic!("recording {provider} failed: {e:#}"));
    }
    for (provider, _) in providers {
        assert_eq!(
            read_history(root, provider, 0, None).points.len(),
            1,
            "{provider} history keeps its one observation"
        );
    }
    assert!(root.join("quota/history/agy.jsonl").is_file());
}

#[test]
fn agy_snapshot_key_is_optional() {
    let old: QuotaSnapshot = serde_json::from_str(r#"{"claude":null,"codex":null}"#)
        .expect("a snapshot without an agy key still reads");
    assert!(old.agy.is_none());

    let value = serde_json::to_value(QuotaSnapshot::default()).unwrap();
    let mut keys: Vec<&String> = value.as_object().expect("an object").keys().collect();
    keys.sort();
    assert_eq!(keys, ["claude", "codex"], "agy None writes no agy key");

    let dir = tempdir().unwrap();
    let quota = reading(1_797_000_000, 12.0);
    cache::write_provider(dir.path(), "agy", &quota).unwrap();
    let read = read_snapshot(dir.path())
        .agy
        .expect("read_snapshot reads agy.json");
    assert_eq!(read.observed_at, quota.observed_at);
}

/// Runs a poll whose agy call blocks until stopped, checks it is still
/// running after 100 ms, sets the flag and waits up to 5 s for it to return.
fn stop_a_blocked_poll(root: &Path) {
    let shutdown = Arc::new(AtomicBool::new(false));
    let (thread_root, thread_flag) = (root.to_path_buf(), Arc::clone(&shutdown));
    let poll = std::thread::spawn(move || {
        let mut state = ProviderState::new();
        poll_agy_with(
            &thread_root,
            &mut state,
            &thread_flag,
            native_lane,
            read_until_stopped,
        );
    });
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        !poll.is_finished(),
        "the poll returned before the agy call was stopped"
    );
    shutdown.store(true, Ordering::SeqCst);
    let started = Instant::now();
    while !poll.is_finished() && started.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        poll.is_finished(),
        "the poll still blocks 5 s after the stop flag was set"
    );
    poll.join().unwrap();
}

#[test]
fn agy_stop_publishes_nothing() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let quota = reading(real_now() - 5, 30.0);
    cache::write_provider(root, "agy", &quota).unwrap();
    record_successful_observation(root, "agy", &quota).unwrap();
    let cache_path = cache::provider_path(root, "agy");
    let before = std::fs::read(&cache_path).unwrap();

    stop_a_blocked_poll(root);
    let after = std::fs::read(&cache_path).unwrap();
    assert_eq!(after, before, "a stop rewrote agy.json");
    assert_eq!(read_history(root, "agy", 0, None).points.len(), 1);

    let flag = Arc::new(AtomicBool::new(false));
    let mut state = ProviderState::new();
    poll_agy_with(
        root,
        &mut state,
        &flag,
        native_lane,
        read_stopped_with_error,
    );
    assert_eq!(
        std::fs::read(&cache_path).unwrap(),
        before,
        "an error from a stopped agy call was recorded as a poll failure"
    );
}
