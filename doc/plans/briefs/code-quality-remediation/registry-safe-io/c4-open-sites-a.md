# registry-safe-io / C4: hand-rolled no-follow reads and opens moved onto the primitives

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. This is the only wave-2 unit: the survey of the opens outside `src/fs/safe_fs/**` and `src/fs/safe_read/**` found five sites that equal a bounded-read or directory primitive and nine sites that equal the plain read-only opener `open_read_no_follow`; every other site stays (list below).

## Goal
Four functions open a file by path with `OpenOptions` and `O_NOFOLLOW | O_NONBLOCK`, check that it is a regular file, and read it up to a byte limit; a fifth opens a directory by path. Wave 1 (worker C2) added `crate::fs::safe_read::read_bounded_no_follow` and `read_to_string_no_follow` for exactly that read, and `safe_open_dirfd` already opens a directory with `O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`. After this change each of the five calls the primitive. Nine more functions open a file read-only with exactly `O_NOFOLLOW | O_NONBLOCK`, no mode and no other flag, and keep the `File` for a seek, a stream, a tail read or a metadata check; wave 1 added `crate::fs::safe_fs::open_read_no_follow(path: &Path) -> std::io::Result<File>` with those flags, and each of the nine replaces only its open expression with it. Flags, mode and bound stay what each site has today.

## Files owned
`src/fs/jsonl_spool.rs`, `src/verify/review/gate.rs`, `src/plan_session/owner_watch.rs`, `src/stage_cache/base_checkout.rs`, `src/orchestrator/core/inbox_drain/entry.rs`, `src/tokens/tail.rs`, `src/commands/hook/blocks.rs`, `src/verify/criteria/cache_fingerprint.rs`, `src/pressure/record.rs`, `src/models/forward_receipt/load.rs`, `src/os_confine/scratch/marker.rs`. Their test files only where a changed message forces an edit (none is expected).

## Read only
The primitives, as C2 left them (the tree has them when you start):
- `read_bounded_no_follow(path: &Path, max_bytes: u64) -> anyhow::Result<Vec<u8>>` and `read_to_string_no_follow(path: &Path, max_bytes: u64) -> anyhow::Result<String>` in `crate::fs::safe_read`: open read-only with `O_NOFOLLOW | O_NONBLOCK` (plus `O_CLOEXEC`), refuse a non-regular file, refuse a file over `max_bytes` with the typed `OverLimit`, read at most `max_bytes + 1` bytes. The open error keeps its `io::Error` in the chain, so `crate::fs::safe_read::is_not_found(&error)` is true for a missing path.
- `crate::fs::safe_fs::safe_open_dirfd(&Path) -> Result<OwnedFd>`.
- `crate::fs::safe_fs::open_read_no_follow(path: &Path) -> std::io::Result<File>`: `OpenOptions` read-only with `custom_flags(O_NOFOLLOW | O_NONBLOCK)`, the same error values as the `.open(path)` call it replaces.

## Start from
`read_complete_lines` in `jsonl_spool.rs`; `read_ledger` in `verify/review/gate.rs`; `read_holder` in `plan_session/owner_watch.rs`; `read_unlinked` in `stage_cache/base_checkout.rs`; `check_session_dir` and `read_regular` in `inbox_drain/entry.rs`; `read_lines`, `read_fragment` and `read_range` in `tokens/tail.rs`; `open_ledger` in `commands/hook/blocks.rs`; `digest_regular_file` in `verify/criteria/cache_fingerprint.rs`; `read_plan` in `pressure/record.rs`; `load_receipts` in `models/forward_receipt/load.rs`; `read` in `os_confine/scratch/marker.rs`.

## Steps
1. `jsonl_spool.rs::read_complete_lines`: replace the `OpenOptions` open, the `is_file` check and the `take(max_bytes + 1)` read with `read_bounded_no_follow(path, max_bytes)`. A missing path (`is_not_found`) still returns `Ok(Vec::new())`. Any other error returns with the context `Failed to read <path>`. The line splitting, the row cap and the `exceeds its {max_rows}-row cap` error stay. The byte-cap error text becomes `OverLimit`'s own.
2. `verify/review/gate.rs::read_ledger`: the body becomes `read_to_string_no_follow(path, MAX_LEDGER_BYTES).ok()`. Every failure (open, not a file, over the cap, invalid UTF-8) stays `None`, as today.
3. `plan_session/owner_watch.rs::read_holder`: read with `read_bounded_no_follow(path, HOLDER_MAX_BYTES).ok()?`, with a private `const HOLDER_MAX_BYTES: u64 = 4096;` replacing the two literal `4096`s. The JSON parse and the `pid != 0` filter stay. The tests `read_holder_pid` on a symlink, an oversized file and invalid content keep passing unchanged.
4. `stage_cache/base_checkout.rs::read_unlinked`: the body becomes `read_to_string_no_follow(path, HEAD_MAX_BYTES as u64).ok()`; drop the `read_open_bounded` import when nothing else uses it. `HEAD_MAX_BYTES` stays a `usize` (a test repeats a space that many times).
5. `inbox_drain/entry.rs::check_session_dir`: open `root.join(name)` with `safe_open_dirfd` and drop the descriptor; the error string becomes `format!("cannot open it as a directory without following links: {error:#}")`. Leave the body of `read_regular` (it refuses `nlink != 1` and answers with a typed `Regular::Refused`, which no primitive does; step 6 replaces only its open expression) and `remove_tree` (see Traps) as they are.
6. Plain opens. In each function below replace only the open expression, `OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)` (or `File::options()` / `fs::OpenOptions` spelled the same), with `crate::fs::safe_fs::open_read_no_follow(path)`. The surrounding `match`, `?`, `.ok()?`, error classification (`ELOOP`, `NotFound`), `metadata` check, seek and read stay as written; keep a comment that explains why the open must not follow a link or block, and move it above the call. The nine open expressions: `tokens/tail.rs` (three: `read_lines`, `read_fragment`, `read_range`), `commands/hook/blocks.rs::open_ledger`, `verify/criteria/cache_fingerprint.rs` (`digest_regular_file`, whose `.ok()?` stays), `pressure/record.rs::read_plan`, `models/forward_receipt/load.rs::load_receipts`, `os_confine/scratch/marker.rs::read`, and `orchestrator/core/inbox_drain/entry.rs::read_regular` (its single-link and size check stay as written).
7. Remove every import your edits leave unused (`OpenOptions`, `OpenOptionsExt`, `Read`, `File`, and `libc` where nothing else in the file uses it) and nothing else.

## Sites that stay (do not edit)
Each differs from every primitive in flags, mode, bound or what it keeps open:
- Lock files, the fd kept for `flock`: `plan_server/lock.rs`, `host_verify/wait_state.rs::lock_state`, `fs/daemon_state.rs` (both), `quota/shared.rs::open_lock`, `commands/hook/forward_receipt.rs::lock_receipts`, `orchestrator/signals/merge_launch.rs`, `orchestrator/merge_lifecycle/cleanup_guard.rs`, `orchestrator/terminal/tmux/viewer/start_lock.rs`, `subagent_lifecycle/lock.rs` (claim create), `fs/locking.rs::lock_plan` (C2's file).
- Read-only opens whose flag set differs from `O_NOFOLLOW | O_NONBLOCK` (no `O_NONBLOCK`, so a FIFO would block the open): `subagent_lifecycle/claude_files.rs` (both), `subagent_lifecycle/append.rs::journal_lacks_final_newline`, `subagent_lifecycle/lock.rs` (the owner read at the second open), `commands/subagents/classify/entry.rs`. `pressure/record/publication.rs::open_append` appends and stays.
- An owner check on the descriptor: `models/forward_receipt/locator.rs::read_bounded_prefix`, `commands/subagents/classify/entry.rs`.
- Creates and appends that keep the fd: `planning/guidance/plugin.rs::write_new` (no size limit; `safe_create_new` caps at 4 MiB), `stage_cache/base_checkout.rs::write_git_file` (truncate, default mode), `pressure/record.rs` temp file, `pressure/codex_run/log_file.rs`, `native_worker/supervisor/io.rs`, `native_worker/runner.rs::open_log`, `sandbox/control_surfaces/session_denies_ref_store.rs`, `host_verify/store/live_log.rs`.
- Opens relative to a directory fd, or part of a primitive or a macOS-gated copy: `git/merge/checkout_files.rs`, `host_verify/store/groups.rs` (already `open_safely`), `stage_cache/mod.rs::open_owned`, `verify/contracts/store_generation.rs`, `fs/safe_replace.rs`, `fs/no_follow_tree.rs`, `native_worker/boundary/private_root*.rs`, `os_confine::scratch` (moved by another stage).
- No `O_NOFOLLOW`, an operator-chosen path: `commands/usage/bounded_lines.rs`, `commands/subagents/native_start.rs::read_text_file`.

## Traps
- `inbox_drain::remove_tree` stays on `std::fs::remove_dir_all`: the capped `safe_remove_tree_in_workdir` stops at 4096 entries and a session can fill its own inbox directory past that, which would fail every drain. Do not replace it.
- A site that reads `NotFound` as "absent" must test `is_not_found(&error)` on the anyhow chain, not `io::ErrorKind` on the top error.
- Anchor every edit by function name, not by line: `inbox_drain/entry.rs` sits in `orchestrator/core`, which other stages reshaped.
- Tests that pin symlink and FIFO refusal exist for each function (`fs::append_contract_tests`, `owner_watch` tests, `base_checkout_tests`, the review gate tests); do not weaken them.
- `src/os_confine/scratch/marker.rs` is the confinement stage's copy of the scratch marker reader; if the file is absent, stop and report it.

## Done when
- `rg -n 'custom_flags' <the eleven files of Files owned>` prints only the `write_git_file` line of `stage_cache/base_checkout.rs`, the temp-file create of `pressure/record.rs` and the marker write of `os_confine/scratch/marker.rs`.
- `rg 'check_session_dir' -A8 src/orchestrator/core/inbox_drain/entry.rs` shows `safe_open_dirfd`.

## Proof
```bash
cd loom
cargo build --all-targets
cargo test --lib fs::
cargo test --lib verify::review::
cargo test --lib plan_session::owner_watch
cargo test --lib stage_cache::
cargo test --lib orchestrator::core::inbox_drain
cargo test --lib tokens::
cargo test --lib commands::hook::
cargo test --lib verify::criteria::
cargo test --lib pressure::
cargo test --lib models::forward_receipt
cargo clippy --all-targets -- -D warnings
```
