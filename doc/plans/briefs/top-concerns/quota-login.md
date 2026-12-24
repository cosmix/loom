# quota-login: never send an expired token, and use a refreshed one quickly

Read `common.md` beside this file first.

**Defect.** `credentials.rs` never reads the token's expiry, so an expired token is sent, answered 401, and the error path doubles the interval up to 15 minutes. `poller.rs` keeps the old due time when Claude Code refreshes the token.

**Owns:** `loom/src/quota/credentials.rs`, `loom/src/quota/credentials_tests.rs`, `loom/src/quota/claude.rs`, `loom/src/quota/claude_tests.rs`, `loom/src/quota/poller.rs`, `loom/src/quota/poller_tests.rs`.

**`credentials.rs`**

- `pub struct Account { pub token: String, pub plan: Option<String>, pub expires_at: Option<i64> }`. No `Debug`: it holds a secret.
- `impl Account { pub fn is_expired(&self, now: i64) -> bool }`: true when `expires_at` is `Some` and `<= now`.
- `account` and `resolve_account` return `Result<Account>`. Expiry is `claudeAiOauth.expiresAt`, read as a number and passed through `model::normalize_epoch`, which takes seconds or milliseconds. Missing or not a number means unknown: `None`, never expired.
- Keep the Keychain-then-file order and the `no claude.ai login` error.

**`claude.rs`**

- `#[derive(Debug)] pub struct LoginExpired;` implementing `std::error::Error`; `Display` is `login expired, waiting for Claude Code to refresh it`.
- `fn status_error(status: u16, retry_after_secs: Option<u64>) -> Option<anyhow::Error>`: 429 gives `RateLimited`, 401 `LoginExpired`, any other non-success `HTTP <n>` (403 included). `fetch` uses it.
- `pub fn fetch_account(client: &reqwest::blocking::Client, account: &Account, now: i64) -> Result<ProviderQuota>`: `LoginExpired` without any request when expired, else `fetch` with `plan` set.

**`poller.rs`** (354 lines; `poll_claude` is near 50 lines and must not grow)

- `const TOKEN_RECHECK: Duration = Duration::from_secs(30);` and `token_key: Option<String>` on `ProviderState`, set by `poll_claude`. The fetch closure becomes `claude::fetch_account`.
- `fn recheck_token(state: &mut ProviderState, now: Instant, recheck_at: &mut Instant, current: impl FnOnce() -> Option<String>)`. Return at once when the state is healthy (no `last_error` and `interval <= POLL_INTERVAL`) or `now < *recheck_at`. Otherwise set `*recheck_at = now + TOKEN_RECHECK`; when `current()` is `Some` and differs from `state.token_key`, set `state.next_due = now`.
- `run_quota_poller` calls it before the Claude due test, looking the key up with `credentials::account` and `shared::token_key`. A healthy daemon must do no extra lookup: each one starts `security` on macOS.

**Traps.** The token never appears in an error, a log or a `Debug` output. A reading that carries an error does not count for unit placement (`pressure.rs`); leave that policy alone. `shared.rs` belongs to the next unit: until it runs, `LoginExpired` takes the generic error path, which is fine.

**Tests.** `"expiresAt":1700000000000` gives `Some(1_700_000_000)`; no field gives `None` and is not expired; `status_error(401, None)` downcasts to `LoginExpired`; `recheck_token` with an error and a new key makes the state due; a healthy state never calls the lookup (make the closure panic). Use invented tokens only. Never open a real credentials file.

**Contract file (never write):** `loom/src/quota/expired_login_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib quota::` passes.
