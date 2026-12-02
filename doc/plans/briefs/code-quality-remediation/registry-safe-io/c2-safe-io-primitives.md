# registry-safe-io / C2: safe IO primitives

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal
Add the primitives the rest of the code lacks and fold the duplicated ones into one: a path-based bounded read that refuses a symlink (`safe_read::read_bounded_no_follow`, with its text form), and the one path-based read-only opener (`safe_fs::open_read_no_follow`) that returns the `File`, for wave 2. Merge the two in-place writers that differ only in file mode, and let `locking::locked_read` use the new read instead of its own open. Worker C3 starts at the same time and calls the pinned signatures below, and it does not compile until they exist: land steps 1, 1a and the `MAX_LOCKED_FILE_BYTES` change of step 2 first, before the writer merge and the tests. Wave 2 (worker C4) calls them too. No tree remover is added or moved: `src/fs/safe_fs/write/tree.rs` and the other recursive removers stay as they are.

## Files owned
- Edit `src/fs/safe_read.rs`, `src/fs/safe_read/**`, `src/fs/locking.rs`, `src/fs/locking/tests.rs`, `src/fs/lexical.rs` (only if a change forces it), `src/fs/mod.rs`.
- Edit `src/fs/safe_fs.rs` (the parent module file) and `src/fs/safe_fs/**`.
- Test files `src/fs/safe_fs_write_tests.rs` and `src/fs/safe_fs_tests.rs` are not owned: they import through the `safe_fs` facade, which keeps its names.

## Read only
`src/fs/safe_io_contract_tests.rs` (frozen; it exists before you start). The contract session already added `#[cfg(test)] mod safe_io_contract_tests;` to `src/fs/mod.rs`; add that line, next to the other `contract_tests` lines, only if `rg -n 'safe_io_contract_tests' src/fs/mod.rs` finds nothing. It calls `read_bounded_no_follow` (`anyhow::Result`; an oversized file's error carries `crate::fs::safe_read::OverLimit`, so `error.downcast_ref::<OverLimit>()` is `Some`) and, on Linux, reads `/proc/self/status` with a 16-byte bound; `read_open_bounded` already refuses that file because its `fstat` size is 0 and the read itself is capped at the bound plus one byte, so keep the read going through `read_open_bounded`.

## Start from
`read_bounded`, `read_open_bounded`, `read_capped`, `OverLimit` in `src/fs/safe_read.rs`; `safe_locked_write_in_workdir` and `safe_write_with_mode_in_workdir` in `src/fs/safe_fs/write.rs`; `open_no_follow`, `read_opened`, `locked_read` in `src/fs/locking.rs`.

## Steps
1. In `safe_read.rs` add, public:
   `pub fn read_bounded_no_follow(path: &Path, max_bytes: u64) -> Result<Vec<u8>>`. Open `path` with `crate::fs::safe_fs::open_read_no_follow` (step 1a; a symlink final component fails with `ELOOP`; `O_NONBLOCK` lets a FIFO reach the regular-file check), then call `read_open_bounded(file, path, bound)` with `bound = usize::try_from(max_bytes).unwrap_or(usize::MAX)`. Wrap the open error with context `Refusing unsafe read of <path>`; the `io::Error` stays in the chain, so `is_not_found` still sees `ENOENT`. A non-regular file is refused, a file over the bound gives the typed `OverLimit`, and at most `bound + 1` bytes are read. Only the final component is checked, not intermediate directories.
   Beside it add `pub fn read_to_string_no_follow(path: &Path, max_bytes: u64) -> Result<String>`: `read_bounded_no_follow` then `String::from_utf8` with context `Failed to read file: <path>: not valid UTF-8`. Workers C3 and C4 call both functions and `locking::MAX_LOCKED_FILE_BYTES`; keep these exact names and signatures.
1a. In `safe_fs.rs` add `pub(crate) fn open_read_no_follow(path: &Path) -> std::io::Result<File>` (import `std::fs::{File, OpenOptions}` and `std::os::unix::fs::OpenOptionsExt`): `OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)`. Doc comment: the final path component is never followed; `O_NONBLOCK` lets a FIFO open so the caller's regular-file check can refuse it and has no effect on a regular file; std adds `O_CLOEXEC`. It is the single owner of this open: wave 2 moves the hand-rolled copies in other modules onto it, and the bounded read above uses it. Add three tests in `src/fs/safe_read/tests.rs`: it opens a regular file, it fails with `ELOOP` on a symlink to a regular file, and it returns on a FIFO without blocking.
2. `locking.rs`: delete `open_no_follow` and `read_opened`. `MAX_LOCKED_FILE_BYTES` becomes `pub(crate) const MAX_LOCKED_FILE_BYTES: u64 = 64 * 1024 * 1024;` (same value). `locked_read` keeps taking the parent-directory lock, then returns `read_to_string_no_follow(path, MAX_LOCKED_FILE_BYTES)`. `locked_update` calls both deleted helpers today (`locking.rs`, the `match open_no_follow(path)` inside it), so migrate it in the same edit: still holding its exclusive parent-directory lock, it calls `read_to_string_no_follow(path, MAX_LOCKED_FILE_BYTES)`; an error for which `crate::fs::safe_read::is_not_found(&error)` is true becomes `String::new()` (the missing-file-as-empty branch); every other error (a symlink, a non-regular file, an oversized file, invalid UTF-8) is returned with context `Failed to open file for update: <path>` before `modify` runs, so nothing is written. Add two tests in `src/fs/locking/tests.rs`: `locked_update_creates_an_absent_file` (`locked_update` on an absent file passes `""` to the modifier and creates the file with the modifier's output) and `failed_modifier_leaves_the_old_bytes` (a modifier that returns `Err` leaves the existing file's bytes unchanged). The existing `test_locked_update_refuses_a_symlinked_file_and_leaves_the_target` must pass unchanged. Leave the plan-lock open (`lock_plan`): it creates a file with a mode and keeps the fd for `flock`, which is a different job.
3. In-place writer: in `write.rs` add one private function that opens with `open_locked_regular(dirfd, relpath, O_WRONLY | O_CREAT, create_mode)`, truncates, writes, applies `fchmod` only when a forced mode is given, and fsyncs, in the order `safe_write_with_mode_in_workdir` has today (truncate, write, optional fchmod, fsync). `safe_locked_write_in_workdir` calls it with mode `0o600` and no forced mode; `safe_write_with_mode_in_workdir` calls it with the caller's mode as both. Both public functions keep their signatures and error texts (`safe_fs: ftruncate failed on ...`, `fchmod failed`, `fsync failed`).
4. Add tests beside the code that do not repeat the frozen contract cases: `read_to_string_no_follow` refuses invalid UTF-8 with the stated context; `read_bounded_no_follow` on a FIFO returns an error without blocking; `read_bounded_no_follow` on a missing path returns an error for which `is_not_found` is true.

## Traps
- `read_bounded_no_follow` takes a `u64` bound; `read_bounded` and `read_open_bounded` take `usize`. Do not change those two: about ten callers use them.
- `O_NONBLOCK` must stay: opening a FIFO without it blocks before the regular-file check.
- The write order in step 3 is observable (a crash between `fchmod` and `fsync`); keep it. `safe_locked_write_in_workdir` never forces a mode on an existing file.
- `safe_fs/write.rs` is 271 lines and `safe_fs.rs` 318; keep both under 400.
- Leave `src/fs/safe_write.rs` alone if it still exists: another stage deletes it.
- Never weaken `safe_open_dirfd` (`O_NOFOLLOW | O_DIRECTORY`) or the limits of `safe_remove_tree_in_workdir`; do not move or edit `src/fs/safe_fs/write/tree.rs`.
- Do not add an opener or wrapper beyond the names above and `open_read_no_follow`; its flags are exactly `O_NOFOLLOW | O_NONBLOCK`, read-only, no mode.

## Done when
- Contracts `bounded-read-refuses-a-symlink` and `bounded-read-refuses-an-oversized-file` pass (the main agent runs them once the whole wave has returned).
- `rg 'fn open_no_follow|fn read_opened' src/fs/locking.rs` prints nothing; `rg -n 'read_to_string_no_follow' src/fs/locking.rs` prints two lines (`locked_read` and `locked_update`).
- `locked_update_creates_an_absent_file` and `failed_modifier_leaves_the_old_bytes` pass in `fs::locking::tests`.

## Proof
The test targets do not compile while the other wave-1 units are unfinished (the frozen contract files name their items), so prove the library only:
```bash
cd loom
cargo check --lib
```
The main agent formats the tree and runs `cargo test --lib fs::` and the clippy gate after the wave.
