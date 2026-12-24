# quota-locks: hold the interval on an expired login and prune retired locks

Read `common.md` beside this file first. `quota-login` has finished: `super::claude::LoginExpired` exists.

**Owns:** `loom/src/quota/shared.rs`, `loom/src/quota/shared_tests.rs`, `loom/src/fs/locking.rs`, `loom/src/orchestrator/terminal/tmux/viewer/start_lock.rs`.

**Why this is not a floor-lane unit.** Several daemons share `~/.loom/quota`. Removing a lock file another process is opening gives two holders of "the same" lock, and no ordinary test shows it.

1. `shared.rs`: `pub(super) fn apply_login_expired(state: AccountState, now: i64) -> AccountState`: rate-limit count 0, `last_error` the `LoginExpired` text, next poll after `POLL_INTERVAL` with no doubling, the last reading kept. `poll_shared` downcasts `LoginExpired` beside the `RateLimited` arm.
2. Move `is_at_path` from `start_lock.rs` to `loom/src/fs/locking.rs` as `pub(crate) fn is_at_path(file: &File, path: &Path) -> std::io::Result<bool>`; `start_lock.rs` imports it and behaves as before.
3. `shared.rs`: `fn lock_current(path: &Path) -> Result<File>`: up to eight times open the lock, take it exclusively, and return it only when `is_at_path` says the file is still the one at the path; then fail with a clear error. `poll_shared` uses it.
4. `prune_stale` also considers `claude-*.lock` of other keys: only when its mtime is older than `STALE_KEY_AGE` and the sibling `.json` is missing or as old. Then open it, `try_lock_exclusive` (skip when held, never wait: the caller holds its own lock), check `is_at_path`, and remove it while holding the lock. Put this in its own helper. The own key's files and the JSON rule stay as they are.

**Existing test to change.** `stale_state_of_other_keys_is_pruned_but_locks_and_fresh_state_stay` asserts that an old, unheld lock survives. That is the behaviour being fixed: assert it is gone and rename the test. The tests that keep a held lock must pass unchanged, and so must `token_key_digest_is_pinned`.

**New tests.** An unlocked `claude-bb.lock` aged 25 hours with no JSON is gone after polling `aa`; a held one stays; a poller that waited on a lock whose file was removed ends up holding the lock now at the path; two expired-login polls leave the interval at 180 s.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib quota::` and `... --lib orchestrator::terminal::tmux::viewer::` pass.
