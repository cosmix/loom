use super::*;
use tempfile::tempdir;

#[test]
fn next_interval_resets_to_the_poll_interval_on_success() {
    assert_eq!(next_interval(MAX_BACKOFF, false), POLL_INTERVAL);
}

#[test]
fn next_interval_doubles_on_failure() {
    assert_eq!(next_interval(POLL_INTERVAL, true), POLL_INTERVAL * 2);
}

#[test]
fn next_interval_caps_at_the_max_backoff() {
    let almost_max = MAX_BACKOFF - Duration::from_secs(1);
    assert_eq!(next_interval(almost_max, true), MAX_BACKOFF);
    assert_eq!(next_interval(MAX_BACKOFF, true), MAX_BACKOFF);
}

#[test]
fn rate_limit_backoff_uses_the_servers_retry_after() {
    assert_eq!(rate_limit_backoff(Some(600)), Duration::from_secs(600));
}

#[test]
fn rate_limit_backoff_floors_a_short_retry_after_at_the_minimum() {
    assert_eq!(rate_limit_backoff(Some(30)), RATE_LIMIT_MIN_BACKOFF);
}

#[test]
fn rate_limit_backoff_defaults_to_the_minimum_without_a_retry_after() {
    assert_eq!(rate_limit_backoff(None), RATE_LIMIT_MIN_BACKOFF);
}

fn successful_quota(observed_at: i64) -> crate::quota::model::ProviderQuota {
    crate::quota::model::ProviderQuota {
        observed_at,
        windows: vec![crate::quota::model::QuotaWindow {
            kind: crate::quota::model::WindowKind::FiveHour,
            used_percent: 42.0,
            resets_at: Some(2_000),
        }],
        plan: None,
        error: None,
    }
}

#[test]
fn finish_poll_appends_history_only_after_the_snapshot_write_succeeds() {
    let dir = tempdir().unwrap();
    let mut state = ProviderState::new();

    finish_poll(
        "claude",
        dir.path(),
        &mut state,
        successful_quota(chrono::Utc::now().timestamp()),
    );

    let history = crate::quota::read_history(dir.path(), "claude", 0, None);
    assert_eq!(history.points.len(), 1);
}

#[test]
fn finish_poll_does_not_append_history_when_the_snapshot_write_fails() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("target.json");
    std::fs::write(&target, "unchanged").unwrap();
    std::fs::create_dir_all(cache::quota_dir(dir.path())).unwrap();
    std::os::unix::fs::symlink(&target, cache::provider_path(dir.path(), "claude")).unwrap();
    let mut state = ProviderState::new();

    finish_poll("claude", dir.path(), &mut state, successful_quota(1_000));

    let history = crate::quota::read_history(dir.path(), "claude", 0, None);
    assert_eq!(
        history.diagnostics.source,
        crate::quota::HistorySourceState::Missing
    );
}

fn account_after(limits: u32) -> AccountState {
    let state = shared::apply_success(AccountState::default(), successful_quota(1_000), 1_000);
    (0..limits).fold(state, |s, _| shared::apply_rate_limited(s, None, 2_000))
}

#[test]
fn a_second_account_without_a_reading_clears_the_first_accounts_quota() {
    let dir = tempdir().unwrap();
    let mut state = ProviderState::new();
    project_account(dir.path(), &mut state, &account_after(0), 1_000);
    assert!(cache::read_provider(dir.path(), "claude").is_some());

    let second = AccountState {
        consecutive_rate_limits: 1,
        ..AccountState::default()
    };
    project_account(dir.path(), &mut state, &second, 2_000);

    assert!(cache::read_provider(dir.path(), "claude").is_none());
}

#[test]
fn a_failed_cache_write_keeps_its_backoff() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("target.json");
    std::fs::write(&target, "unchanged").unwrap();
    std::fs::create_dir_all(cache::quota_dir(dir.path())).unwrap();
    std::os::unix::fs::symlink(&target, cache::provider_path(dir.path(), "claude")).unwrap();

    let mut state = ProviderState::new();
    let expected_backoff = next_interval(state.interval, true);
    let before = Instant::now();
    project_account(dir.path(), &mut state, &account_after(0), 1_000);

    assert_eq!(state.interval, expected_backoff);
    assert!(state.next_due >= before + expected_backoff);
}

#[test]
fn an_unconfirmed_429_keeps_the_last_reading_without_an_error() {
    let dir = tempdir().unwrap();
    let mut state = ProviderState::new();
    project_account(dir.path(), &mut state, &account_after(0), 1_000);
    project_account(dir.path(), &mut state, &account_after(1), 2_000);

    let cached = cache::read_provider(dir.path(), "claude").unwrap();
    assert_eq!(cached.error, None);
    assert_eq!(cached.windows, successful_quota(1_000).windows);
    assert_eq!(cached.observed_at, 1_000);
}

#[test]
fn the_third_consecutive_429_writes_rate_limited_and_keeps_the_windows() {
    let dir = tempdir().unwrap();
    let mut state = ProviderState::new();
    project_account(dir.path(), &mut state, &account_after(0), 1_000);
    project_account(dir.path(), &mut state, &account_after(3), 2_000);

    let cached = cache::read_provider(dir.path(), "claude").unwrap();
    assert_eq!(cached.error.as_deref(), Some("rate limited"));
    assert_eq!(cached.windows.len(), 1);
}

#[test]
fn projection_schedules_the_next_poll_from_the_account_state() {
    let dir = tempdir().unwrap();
    let mut state = ProviderState::new();
    let before = Instant::now();
    project_account(dir.path(), &mut state, &account_after(1), 2_000);

    assert_eq!(state.interval, RATE_LIMIT_MIN_BACKOFF);
    assert!(state.next_due >= before + RATE_LIMIT_MIN_BACKOFF);
}

fn agy_state_after_success(root: &Path) -> ProviderState {
    let mut state = ProviderState::new();
    apply_agy_poll(
        root,
        &mut state,
        Some(Ok(successful_quota(epoch_now() - 5))),
    );
    state
}

fn native_lane() -> AgyLane {
    AgyLane::Native
}

fn unavailable_lane() -> AgyLane {
    AgyLane::Unavailable("no agy".to_string())
}

fn read_until_stopped(
    _now: i64,
    shutdown: &Arc<AtomicBool>,
) -> anyhow::Result<Option<ProviderQuota>> {
    while !shutdown.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(10));
    }
    Ok(None)
}

fn read_error_after_stop(
    _now: i64,
    shutdown: &Arc<AtomicBool>,
) -> anyhow::Result<Option<ProviderQuota>> {
    shutdown.store(true, Ordering::SeqCst);
    Err(anyhow::anyhow!("agy exited"))
}

fn read_error(_now: i64, _shutdown: &Arc<AtomicBool>) -> anyhow::Result<Option<ProviderQuota>> {
    Err(anyhow::anyhow!("agy exited"))
}

fn read_must_not_run(
    _now: i64,
    _shutdown: &Arc<AtomicBool>,
) -> anyhow::Result<Option<ProviderQuota>> {
    panic!("the agy read must not run");
}

#[test]
fn apply_agy_poll_none_clears_the_cache() {
    let dir = tempdir().unwrap();
    let mut state = agy_state_after_success(dir.path());
    assert!(cache::provider_path(dir.path(), "agy").is_file());

    apply_agy_poll(dir.path(), &mut state, None);

    assert!(!cache::provider_path(dir.path(), "agy").exists());
    assert!(state.last_error.is_none());
}

#[test]
fn apply_agy_poll_some_ok_writes_cache_and_history() {
    let dir = tempdir().unwrap();
    let state = agy_state_after_success(dir.path());

    assert!(cache::read_provider(dir.path(), "agy").is_some());
    assert_eq!(
        super::super::read_history(dir.path(), "agy", 0, None)
            .points
            .len(),
        1
    );
    assert!(state.last_error.is_none());
}

#[test]
fn apply_agy_poll_some_err_keeps_the_windows() {
    let dir = tempdir().unwrap();
    let mut state = agy_state_after_success(dir.path());

    apply_agy_poll(dir.path(), &mut state, Some(Err(anyhow::anyhow!("boom"))));

    let cached = cache::read_provider(dir.path(), "agy").unwrap();
    assert_eq!(cached.windows.len(), 1);
    assert_eq!(cached.error.as_deref(), Some("boom"));
    assert_eq!(state.last_error.as_deref(), Some("boom"));
    assert_eq!(state.interval, POLL_INTERVAL * 2);
}

#[test]
fn shutdown_during_a_blocked_agy_read_joins_within_the_budget() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let _ = agy_state_after_success(&root);
    let cache_path = cache::provider_path(&root, "agy");
    let before = std::fs::read(&cache_path).unwrap();
    let points = super::super::read_history(&root, "agy", 0, None)
        .points
        .len();

    let shutdown = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel();
    let (thread_root, thread_flag) = (root.clone(), Arc::clone(&shutdown));
    thread::spawn(move || {
        let mut state = ProviderState::new();
        poll_agy_with(
            &thread_root,
            &mut state,
            &thread_flag,
            native_lane,
            read_until_stopped,
        );
        let _ = tx.send((state.last_error, state.interval));
    });
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    shutdown.store(true, Ordering::SeqCst);

    let (last_error, interval) = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the poll must end within the daemon's join budget");
    assert_eq!(std::fs::read(&cache_path).unwrap(), before);
    assert_eq!(
        super::super::read_history(&root, "agy", 0, None)
            .points
            .len(),
        points
    );
    assert!(last_error.is_none());
    assert_eq!(interval, POLL_INTERVAL);
}

#[test]
fn an_error_that_races_a_stop_is_not_a_failure() {
    let dir = tempdir().unwrap();
    let flag = Arc::new(AtomicBool::new(false));
    let mut state = ProviderState::new();

    poll_agy_with(
        dir.path(),
        &mut state,
        &flag,
        native_lane,
        read_error_after_stop,
    );

    assert!(state.last_error.is_none());
    assert!(cache::read_provider(dir.path(), "agy").is_none());
}

#[test]
fn an_error_without_a_stop_is_a_failure() {
    let dir = tempdir().unwrap();
    let _ = agy_state_after_success(dir.path());
    let flag = Arc::new(AtomicBool::new(false));
    let mut state = ProviderState::new();

    poll_agy_with(dir.path(), &mut state, &flag, native_lane, read_error);

    assert_eq!(state.last_error.as_deref(), Some("agy exited"));
    assert_eq!(state.interval, POLL_INTERVAL * 2);
    let cached = std::fs::read_to_string(cache::provider_path(dir.path(), "agy")).unwrap();
    assert!(cached.contains("agy exited"));
}

#[test]
fn a_stop_before_the_read_never_calls_it() {
    let dir = tempdir().unwrap();
    let flag = Arc::new(AtomicBool::new(true));
    let mut state = ProviderState::new();

    poll_agy_with(
        dir.path(),
        &mut state,
        &flag,
        native_lane,
        read_must_not_run,
    );

    assert!(state.last_error.is_none());
}

#[test]
fn an_unavailable_lane_clears_the_cache_without_reading() {
    let dir = tempdir().unwrap();
    let _ = agy_state_after_success(dir.path());
    let flag = Arc::new(AtomicBool::new(false));
    let mut state = ProviderState::new();

    poll_agy_with(
        dir.path(),
        &mut state,
        &flag,
        unavailable_lane,
        read_must_not_run,
    );

    assert!(!cache::provider_path(dir.path(), "agy").exists());
}

#[test]
fn new_token_makes_an_unhealthy_state_due() {
    let now = Instant::now();
    let mut state = ProviderState::new();
    state.last_error = Some("login expired".into());
    state.token_key = Some("old-key".into());
    state.next_due = now + POLL_INTERVAL;
    let mut recheck_at = now;
    recheck_token(&mut state, now, &mut recheck_at, || Some("new-key".into()));
    assert_eq!(state.next_due, now);
    assert_eq!(recheck_at, now + TOKEN_RECHECK);
}

#[test]
fn healthy_state_does_not_read_credentials() {
    let now = Instant::now();
    let mut state = ProviderState::new();
    let mut recheck_at = now;
    recheck_token(&mut state, now, &mut recheck_at, || {
        panic!("unexpected lookup")
    });
    assert_eq!(recheck_at, now);
}

#[test]
fn recheck_is_throttled_and_an_unchanged_token_keeps_the_schedule() {
    let now = Instant::now();
    let mut state = ProviderState::new();
    state.interval = MAX_BACKOFF;
    state.token_key = Some("same-key".into());
    state.next_due = now + MAX_BACKOFF;
    let mut recheck_at = now;
    recheck_token(&mut state, now, &mut recheck_at, || Some("same-key".into()));
    assert_eq!(state.next_due, now + MAX_BACKOFF);
    recheck_token(&mut state, now, &mut recheck_at, || {
        panic!("lookup was not throttled")
    });
}

#[test]
fn a_login_that_disappears_after_a_failed_poll_is_not_looked_up_again() {
    let work = tempfile::tempdir().unwrap();
    let now = Instant::now();
    let mut state = ProviderState::new();
    state.last_error = Some("login expired".into());
    state.interval = MAX_BACKOFF;

    forget_login(work.path(), &mut state);

    let mut recheck_at = now;
    recheck_token(&mut state, now, &mut recheck_at, || {
        panic!("no failure is left to recover from")
    });
    assert_eq!(state.interval, POLL_INTERVAL);
}
