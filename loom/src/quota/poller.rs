//! Daemon-side background thread that keeps the on-disk quota cache warm.
//!
//! One thread polls every provider on independent schedules: each starts at
//! `POLL_INTERVAL` and backs off (doubling, capped at `MAX_BACKOFF`) on
//! consecutive failures, resetting to `POLL_INTERVAL` on success. A 429
//! from Claude uses the server's own `Retry-After` instead of the doubling
//! backoff. Codex scheduling is not persisted across a daemon restart.
//!
//! Claude is polled once per account across every daemon on the machine (see
//! `quota::shared`): the daemon holding the account lock past `next_poll_at`
//! fetches, the others adopt its result into their project cache and wake on
//! the account's schedule. A 429 is shown as `rate limited` only after
//! `RATE_LIMIT_CONFIRMATIONS` in a row; until then the last good reading stays
//! in the cache with no error. While the Claude state is unhealthy, the token
//! is rechecked every `TOKEN_RECHECK`, and a changed one is polled at once.

use super::agy;
use super::claude;
use super::codex;
use super::credentials;
use super::model::ProviderQuota;
use super::shared::{self, AccountState};
use super::{cache, history};
use crate::agy::AgyLane;
use crate::codex::find_codex_path;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub(crate) const POLL_INTERVAL: Duration = Duration::from_secs(180);
const TOKEN_RECHECK: Duration = Duration::from_secs(30);
const MAX_BACKOFF: Duration = Duration::from_secs(900);
const RATE_LIMIT_MIN_BACKOFF: Duration = Duration::from_secs(300);
const CODEX_DEADLINE: Duration = Duration::from_secs(15);
const SLEEP_SLICE: Duration = Duration::from_millis(250);
/// Set by the test environment only: the poller returns at once. Not `LOOM_`-prefixed:
/// test helpers strip every `LOOM_*` variable from the `loom` processes they spawn.
const TEST_DISABLE_ENV: &str = "TEST_LOOM_NO_QUOTA_POLL";

/// Spawn the quota-polling thread.
///
/// `work_root` is the `.loom/work` directory (the same path
/// `collect_status_data` resolves a `WorkDir` from); results are written
/// under `work_root/quota/`. The thread notices `shutdown` within one
/// `SLEEP_SLICE` between polls; a Claude request already in flight can
/// hold it for up to the HTTP request timeout (10s), a codex exchange for up
/// to `RECV_SLICE` plus the 2-second child grace, after which the daemon's
/// 5-second join abandons the thread and exits anyway. An agy read ends
/// within that join once the flag is set: the boundary's owner thread kills
/// and retires the run itself, and a teardown it cannot verify leaves the
/// run directory and lease for the next sweep. The daemon joins its threads
/// one after another against one 5-second deadline, so the agy stop shares
/// that budget with the threads joined before this one. The planning server
/// runs this same thread (detached), so `loom plan` polls agy as well.
pub fn spawn_quota_poller(work_root: PathBuf, shutdown: Arc<AtomicBool>) -> JoinHandle<()> {
    thread::Builder::new()
        .name("quota-poller".to_string())
        .spawn(move || run_quota_poller(&work_root, &shutdown))
        .expect("failed to spawn quota-poller thread")
}

/// Per-provider scheduling and backoff state. Lives only in the poller
/// thread's stack, so a daemon restart starts every provider's backoff over
/// from `POLL_INTERVAL`.
pub(super) struct ProviderState {
    next_due: Instant,
    interval: Duration,
    last_error: Option<String>,
    token_key: Option<String>,
}

impl ProviderState {
    pub(super) fn new() -> Self {
        Self {
            next_due: Instant::now(),
            interval: POLL_INTERVAL,
            last_error: None,
            token_key: None,
        }
    }
}

fn run_quota_poller(work_root: &Path, shutdown: &Arc<AtomicBool>) {
    // A test must not read the login keychain, call the usage endpoint, run `codex`,
    // or write `~/.loom/quota`. `cfg!(test)` covers in-crate tests however their binary
    // is launched; the workspace `.cargo/config.toml` sets the variable for every
    // Cargo-run test binary and the `loom` processes those tests spawn.
    if cfg!(test) || std::env::var_os(TEST_DISABLE_ENV).is_some() {
        return;
    }
    let mut claude_state = ProviderState::new();
    let mut codex_state = ProviderState::new();
    let mut agy_state = ProviderState::new();
    let mut recheck_at = Instant::now();

    while !shutdown.load(Ordering::SeqCst) {
        let now = Instant::now();
        recheck_token(&mut claude_state, now, &mut recheck_at, || {
            let home = dirs::home_dir()?;
            credentials::account(&home)
                .ok()
                .map(|account| shared::token_key(&account.token))
        });
        if now >= claude_state.next_due {
            poll_claude(work_root, &mut claude_state);
        }
        // A Claude poll can outlast a stop: spawn no `codex` child after it.
        if now >= codex_state.next_due && !shutdown.load(Ordering::SeqCst) {
            poll_codex(work_root, &mut codex_state, shutdown);
        }
        // Same reason: start no agy run once a stop is pending.
        if now >= agy_state.next_due && !shutdown.load(Ordering::SeqCst) {
            poll_agy(work_root, &mut agy_state, shutdown);
        }
        thread::sleep(SLEEP_SLICE);
    }
}

fn recheck_token(
    state: &mut ProviderState,
    now: Instant,
    recheck_at: &mut Instant,
    current: impl FnOnce() -> Option<String>,
) {
    if (state.last_error.is_none() && state.interval <= POLL_INTERVAL) || now < *recheck_at {
        return;
    }
    *recheck_at = now + TOKEN_RECHECK;
    if let Some(key) = current() {
        if state.token_key.as_ref() != Some(&key) {
            state.next_due = now;
        }
    }
}

fn epoch_now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// The next poll interval given the current one and whether this poll
/// failed: unchanged on success (resets to `POLL_INTERVAL`), doubled and
/// capped at `MAX_BACKOFF` on failure.
pub(super) fn next_interval(current: Duration, failed: bool) -> Duration {
    if !failed {
        return POLL_INTERVAL;
    }
    current.saturating_mul(2).min(MAX_BACKOFF)
}

/// The backoff to apply after a 429: the server's own `Retry-After` when it
/// gave one, floored at [`RATE_LIMIT_MIN_BACKOFF`] either way.
pub(super) fn rate_limit_backoff(retry_after_secs: Option<u64>) -> Duration {
    retry_after_secs
        .map(Duration::from_secs)
        .unwrap_or(RATE_LIMIT_MIN_BACKOFF)
        .max(RATE_LIMIT_MIN_BACKOFF)
}

fn record_success(provider: &str, state: &mut ProviderState) {
    if state.last_error.is_some() {
        eprintln!("quota: {provider}: recovered");
    }
    state.last_error = None;
    state.interval = next_interval(state.interval, false);
    state.next_due = Instant::now() + state.interval;
}

fn record_error(provider: &str, state: &mut ProviderState, message: String, backoff: Duration) {
    if state.last_error.as_deref() != Some(message.as_str()) {
        eprintln!("quota: {provider}: {message}");
    }
    state.last_error = Some(message);
    state.interval = backoff;
    state.next_due = Instant::now() + state.interval;
}

/// There is no claude.ai login to poll: drop the reading, and the earlier
/// failure that would have `recheck_token` keep looking for a new token.
fn forget_login(work_root: &Path, state: &mut ProviderState) {
    let _ = cache::clear_provider(work_root, "claude");
    state.last_error = None;
    state.interval = POLL_INTERVAL;
    state.next_due = Instant::now() + state.interval;
}

fn poll_claude(work_root: &Path, state: &mut ProviderState) {
    let Some(home) = dirs::home_dir() else {
        let _ = cache::clear_provider(work_root, "claude");
        state.next_due = Instant::now() + state.interval;
        return;
    };
    // No claude.ai login is a common, expected state (e.g. codex-only use) -
    // skip silently rather than treat it as a poll failure worth logging.
    let Ok(account) = credentials::account(&home) else {
        forget_login(work_root, state);
        return;
    };
    let key = shared::token_key(&account.token);
    state.token_key = Some(key.clone());
    let client = match claude::build_client() {
        Ok(client) => client,
        Err(e) => {
            record_error(
                "claude",
                state,
                e.to_string(),
                next_interval(state.interval, true),
            );
            return;
        }
    };

    let now = epoch_now();
    let dir = shared::shared_dir(&home);
    match shared::poll_shared(&dir, &key, now, || {
        claude::fetch_account(&client, &account, epoch_now())
    }) {
        Ok(account) => project_account(work_root, state, &account, now),
        Err(e) => {
            let message = e.to_string();
            let _ = cache::record_failure(work_root, "claude", &message);
            record_error(
                "claude",
                state,
                message,
                next_interval(state.interval, true),
            );
        }
    }
}

/// Write the account's shared reading into this project's cache and align the
/// local schedule with the account's `next_poll_at`. History gets a row only
/// for a reading newer than the project cache held (the history store also
/// drops a repeated `observed_at`, so a re-adopted reading never duplicates).
/// An account with no reading clears the project file, since any cached
/// reading belongs to an account the user has replaced.
pub(super) fn project_account(
    work_root: &Path,
    state: &mut ProviderState,
    account: &AccountState,
    now: i64,
) {
    let error = shared::display_error(account);
    let written = match &account.quota {
        Some(quota) => project_quota(work_root, quota, error.clone()),
        None => cache::clear_provider(work_root, "claude").is_ok(),
    };

    match error {
        _ if !written => record_error(
            "claude",
            state,
            "failed to write quota cache".to_string(),
            next_interval(state.interval, true),
        ),
        Some(message) => record_error("claude", state, message, POLL_INTERVAL),
        None => record_success("claude", state),
    }
    if written {
        state.interval = Duration::from_secs(account.interval_secs);
        let wait = u64::try_from(account.next_poll_at.saturating_sub(now)).unwrap_or(0);
        state.next_due = Instant::now() + Duration::from_secs(wait);
    }
}

/// Returns whether the provider cache write succeeded.
fn project_quota(work_root: &Path, quota: &ProviderQuota, error: Option<String>) -> bool {
    let previous = cache::read_provider(work_root, "claude").map(|q| q.observed_at);
    let projected = ProviderQuota {
        error,
        ..quota.clone()
    };
    if cache::write_provider(work_root, "claude", &projected).is_err() {
        return false;
    }
    if previous.is_none_or(|observed_at| quota.observed_at > observed_at) {
        if let Err(e) = history::record_successful_observation(work_root, "claude", quota) {
            eprintln!("quota: claude: {e}");
        }
    }
    true
}

/// Cache a successful poll and reset the provider's backoff, or - on a cache
/// write failure - treat it as a poll failure so a bad disk state still
/// backs off rather than spinning at `POLL_INTERVAL`.
fn finish_poll(provider: &str, work_root: &Path, state: &mut ProviderState, quota: ProviderQuota) {
    if cache::write_provider(work_root, provider, &quota).is_ok() {
        if let Err(error) = history::record_successful_observation(work_root, provider, &quota) {
            eprintln!("quota: {provider}: {error}");
        }
        record_success(provider, state);
    } else {
        record_error(
            provider,
            state,
            "failed to write quota cache".to_string(),
            next_interval(state.interval, true),
        );
    }
}

/// Record a failed poll on the cache and back the provider off.
fn record_poll_failure(
    provider: &str,
    work_root: &Path,
    state: &mut ProviderState,
    message: String,
) {
    let _ = cache::record_failure(work_root, provider, &message);
    record_error(
        provider,
        state,
        message,
        next_interval(state.interval, true),
    );
}

fn poll_codex(work_root: &Path, state: &mut ProviderState, shutdown: &AtomicBool) {
    let Ok(codex_bin) = find_codex_path() else {
        state.next_due = Instant::now() + state.interval;
        return;
    };

    match codex::poll_once(&codex_bin, CODEX_DEADLINE, shutdown, epoch_now()) {
        Ok(quota) => finish_poll("codex", work_root, state, quota),
        Err(e) => record_poll_failure("codex", work_root, state, e.to_string()),
    }
}

type LaneFn = fn() -> AgyLane;
type ReadFn = fn(i64, &Arc<AtomicBool>) -> anyhow::Result<Option<ProviderQuota>>;

fn poll_agy(work_root: &Path, state: &mut ProviderState, shutdown: &Arc<AtomicBool>) {
    poll_agy_with(
        work_root,
        state,
        shutdown,
        crate::agy::agy_lane,
        agy::poll_once,
    );
}

/// One agy poll with its lane check and reader injected. A stop (`Ok(None)`,
/// or an error after the flag is set) publishes and records nothing.
pub(super) fn poll_agy_with(
    work_root: &Path,
    state: &mut ProviderState,
    shutdown: &Arc<AtomicBool>,
    lane: LaneFn,
    read: ReadFn,
) {
    if matches!(lane(), AgyLane::Unavailable(_)) {
        apply_agy_poll(work_root, state, None);
        return;
    }
    if shutdown.load(Ordering::SeqCst) {
        return;
    }
    match read(epoch_now(), shutdown) {
        Ok(None) => {}
        Ok(Some(quota)) => apply_agy_poll(work_root, state, Some(Ok(quota))),
        Err(_) if shutdown.load(Ordering::SeqCst) => {}
        Err(error) => apply_agy_poll(work_root, state, Some(Err(error))),
    }
}

/// `None`: no agy lane, so clear the cached reading and reschedule quietly.
pub(super) fn apply_agy_poll(
    work_root: &Path,
    state: &mut ProviderState,
    outcome: Option<anyhow::Result<ProviderQuota>>,
) {
    match outcome {
        None => {
            let _ = cache::clear_provider(work_root, "agy");
            state.next_due = Instant::now() + state.interval;
        }
        Some(Ok(quota)) => finish_poll("agy", work_root, state, quota),
        Some(Err(error)) => record_poll_failure("agy", work_root, state, error.to_string()),
    }
}

#[cfg(test)]
#[path = "poller_tests.rs"]
mod tests;
