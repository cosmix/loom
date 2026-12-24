//! Machine-wide, per-account Claude quota state: `~/.loom/quota/claude-<key>.json`.
//!
//! Every daemon on a machine polls with the same claude.ai OAuth token, and
//! the usage endpoint rate-limits per token. Daemons sharing a token therefore
//! share one state file, guarded by an exclusive `flock` on a sibling lock
//! file: only the daemon that takes the lock after `next_poll_at` fetches, the
//! rest adopt its result. `<key>` is a truncated SHA-256 of the token, so
//! accounts stay separate and the token itself is never written anywhere.

use super::cache;
use super::claude::{LoginExpired, RateLimited};
use super::model::ProviderQuota;
use super::poller::{next_interval, rate_limit_backoff, POLL_INTERVAL};
use crate::context::untrusted::inline_safe;
use crate::fs::locking::is_at_path;
use anyhow::{Context, Result};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::fs::{File, Metadata, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Consecutive 429s for one account before `rate limited` is shown.
pub(super) const RATE_LIMIT_CONFIRMATIONS: u32 = 3;

/// State files for keys other than the current one are pruned once this old.
const STALE_KEY_AGE: Duration = Duration::from_secs(24 * 60 * 60);

const RATE_LIMITED: &str = "rate limited";
const MAX_STATE_BYTES: usize = 64 * 1024;
/// Lock files removed under one poller before it gives up.
const REPLACED_LOCK_ATTEMPTS: usize = 8;

/// One account's shared poll state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct AccountState {
    /// Last successful reading; its `error` is always `None`.
    pub quota: Option<ProviderQuota>,
    /// Epoch seconds; nobody fetches before this.
    pub next_poll_at: i64,
    /// Current backoff interval.
    pub interval_secs: u64,
    pub consecutive_rate_limits: u32,
    /// Most recent attempt's error; `None` after a success.
    pub last_error: Option<String>,
}

impl Default for AccountState {
    fn default() -> Self {
        Self {
            quota: None,
            next_poll_at: 0,
            interval_secs: POLL_INTERVAL.as_secs(),
            consecutive_rate_limits: 0,
            last_error: None,
        }
    }
}

pub(super) fn apply_success(state: AccountState, quota: ProviderQuota, now: i64) -> AccountState {
    let mut quota = quota;
    quota.error = None;
    scheduled(
        AccountState {
            quota: Some(quota),
            consecutive_rate_limits: 0,
            last_error: None,
            ..state
        },
        POLL_INTERVAL,
        now,
    )
}

pub(super) fn apply_rate_limited(
    state: AccountState,
    retry_after_secs: Option<u64>,
    now: i64,
) -> AccountState {
    scheduled(
        AccountState {
            consecutive_rate_limits: state.consecutive_rate_limits.saturating_add(1),
            last_error: Some(RATE_LIMITED.to_string()),
            ..state
        },
        rate_limit_backoff(retry_after_secs),
        now,
    )
}

pub(super) fn apply_error(state: AccountState, message: &str, now: i64) -> AccountState {
    let interval = next_interval(Duration::from_secs(state.interval_secs), true);
    scheduled(
        AccountState {
            consecutive_rate_limits: 0,
            last_error: Some(inline_safe(message)),
            ..state
        },
        interval,
        now,
    )
}

/// An expired login is retried at the normal interval: signing in again fixes
/// it, and no request is sent for an expired token.
pub(super) fn apply_login_expired(state: AccountState, now: i64) -> AccountState {
    scheduled(
        AccountState {
            consecutive_rate_limits: 0,
            last_error: Some(LoginExpired.to_string()),
            ..state
        },
        POLL_INTERVAL,
        now,
    )
}

fn scheduled(state: AccountState, interval: Duration, now: i64) -> AccountState {
    AccountState {
        interval_secs: interval.as_secs(),
        next_poll_at: now.saturating_add(interval.as_secs() as i64),
        ..state
    }
}

/// The error to show for this account: a streak of 429s stays hidden until
/// [`RATE_LIMIT_CONFIRMATIONS`] in a row, any other error shows at once.
pub(super) fn display_error(state: &AccountState) -> Option<String> {
    if state.consecutive_rate_limits > 0 {
        return (state.consecutive_rate_limits >= RATE_LIMIT_CONFIRMATIONS)
            .then(|| RATE_LIMITED.to_string());
    }
    state.last_error.clone()
}

/// The shared directory under `home`.
pub(super) fn shared_dir(home: &Path) -> PathBuf {
    home.join(".loom").join("quota")
}

/// First 16 hex chars of the token's SHA-256; never reveals the token.
pub(super) fn token_key(token: &str) -> String {
    crate::utils::sha256_hex(token.as_bytes())[..16].to_owned()
}

#[cfg(test)]
#[test]
fn token_key_digest_is_pinned() {
    assert_eq!(token_key("secret-token"), "930bbdc51b6aed5c");
}

/// Take the account's lock, then either adopt the state another daemon left
/// (before `next_poll_at`) or run `fetch` and record its outcome.
pub(super) fn poll_shared(
    dir: &Path,
    key: &str,
    now: i64,
    fetch: impl FnOnce() -> Result<ProviderQuota>,
) -> Result<AccountState> {
    crate::fs::cache_io::create_dir(dir)?;
    let _lock = lock_current(&dir.join(format!("claude-{key}.lock")))?;

    let path = dir.join(format!("claude-{key}.json"));
    let state = read_state(&path);
    if now < state.next_poll_at {
        return Ok(state);
    }

    let next = match fetch() {
        Ok(quota) => apply_success(state, quota, now),
        Err(e) => apply_failure(state, &e, now),
    };
    crate::fs::cache_io::reject_symlink(&path)?;
    let body = serde_json::to_string(&next).context("failed to serialize quota state")?;
    crate::fs::cache_io::atomic_write(&path, &body)?;
    prune_stale(dir, key);
    Ok(next)
}

fn apply_failure(state: AccountState, error: &anyhow::Error, now: i64) -> AccountState {
    if let Some(limited) = error.downcast_ref::<RateLimited>() {
        apply_rate_limited(state, limited.retry_after_secs, now)
    } else if error.is::<LoginExpired>() {
        apply_login_expired(state, now)
    } else {
        apply_error(state, &error.to_string(), now)
    }
}

/// Missing, unreadable, symlinked, or unparsable state is the default (poll now).
fn read_state(path: &Path) -> AccountState {
    // Anchor above the quota directory so a replacement is refused as well. The
    // anchor is `~/.loom`, which the user may reach through a symlinked $HOME or
    // keep behind a symlink, so it is resolved before the no-follow walk.
    let Some(anchor) = path.parent().and_then(Path::parent) else {
        return AccountState::default();
    };
    let Ok(relative) = path.strip_prefix(anchor) else {
        return AccountState::default();
    };
    let Ok(root) = anchor.canonicalize() else {
        return AccountState::default();
    };
    let Ok(body) = crate::fs::safe_read::read_to_string_bounded(&root, relative, MAX_STATE_BYTES)
    else {
        return AccountState::default();
    };
    let mut state: AccountState = serde_json::from_str(&body).unwrap_or_default();
    state.quota = state.quota.map(cache::sanitize);
    state
}

fn open_lock(path: &Path) -> Result<File> {
    crate::fs::cache_io::reject_symlink(path)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    options
        .open(path)
        .with_context(|| format!("failed to open quota lock: {}", path.display()))
}

/// Open and exclusively lock the file at `path`. Pruning removes lock files, so
/// a lock counts only while its file is still the one at the path.
fn lock_current(path: &Path) -> Result<File> {
    for _ in 0..REPLACED_LOCK_ATTEMPTS {
        let lock = open_lock(path)?;
        lock.lock_exclusive()
            .context("failed to lock quota state")?;
        if is_at_path(&lock, path).context("failed to check quota lock")? {
            return Ok(lock);
        }
    }
    anyhow::bail!("quota lock keeps being replaced: {}", path.display())
}

fn is_stale(metadata: &Metadata) -> bool {
    metadata
        .modified()
        .ok()
        .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
        .is_some_and(|age| age > STALE_KEY_AGE)
}

/// Best effort: token rotation leaves other keys' files behind, so drop the
/// `claude-*.json` and `claude-*.lock` of other keys untouched for a day.
fn prune_stale(dir: &Path, key: &str) {
    let own = format!("claude-{key}.");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("claude-") || name.starts_with(&own) {
            continue;
        }
        if !entry.metadata().is_ok_and(|m| is_stale(&m)) {
            continue;
        }
        if name.ends_with(".json") {
            prune_state(&entry.path());
        } else if name.ends_with(".lock") {
            prune_lock(&entry.path());
        }
    }
}

/// The lock at `path`, taken without waiting; `None` while another process
/// holds it.
fn try_lock_current(path: &Path) -> Option<File> {
    let lock = open_lock(path).ok()?;
    let held =
        FileExt::try_lock_exclusive(&lock).is_ok() && is_at_path(&lock, path).unwrap_or(false);
    held.then_some(lock)
}

/// Remove another key's old state, and its lock with it, while holding that
/// lock: a poll of the key cannot replace the state between the age check and
/// the removal. Never waits: the caller holds a lock.
fn prune_state(path: &Path) {
    let lock_path = path.with_extension("lock");
    let Some(_lock) = try_lock_current(&lock_path) else {
        return;
    };
    if std::fs::symlink_metadata(path).is_ok_and(|state| is_stale(&state)) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(&lock_path);
    }
}

/// Remove an old lock file whose state is gone or as old. It is removed only
/// while locked here and still at the path, so a process that opened it earlier
/// sees the removal in `lock_current`. Never waits: the caller holds a lock.
fn prune_lock(path: &Path) {
    match std::fs::symlink_metadata(path.with_extension("json")) {
        Ok(state) if !is_stale(&state) => return,
        Err(e) if e.kind() != ErrorKind::NotFound => return,
        _ => {}
    }
    if let Some(_lock) = try_lock_current(path) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
