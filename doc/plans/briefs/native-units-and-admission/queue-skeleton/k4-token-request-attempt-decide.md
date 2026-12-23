# queue-skeleton / k4-token-request-attempt-decide

Lane: codex sol, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK4 (claim tokens: types, the prompt head and file access real; claim and give-back stubs), and the stub files of stages `native-lane` and `dispatch` (`request.rs` with a real `check_refusal`, `attempt.rs` with a real stray reader, `decide.rs` and its five children).

## Files you own

- `loom/src/units/token.rs`, `loom/src/units/token_tests.rs` (new)
- `loom/src/units/request.rs`, `loom/src/units/request_check_tests.rs` (new)
- `loom/src/units/attempt.rs`, `loom/src/units/attempt_stray_tests.rs` (new)
- `loom/src/units/watch.rs` (new: `QueueAnswer` real, `answer` a stub; section 4b of the claude-units surface, as written)
- `loom/src/units/decide.rs`, `loom/src/units/decide/fill.rs`, `decide/ready.rs`, `decide/ends.rs`, `decide/checks.rs`, `decide/reviews.rs` (all new under `decide/`)

## Read first

- `shared-types.md` section `token.rs`.
- `claude-units/skeleton-surface.md` sections 2 and 3 (copy every declaration and doc comment; its section 1 is replaced by `is_unit_id`, merge list S1).
- `native-lane/skeleton-surface.md` section `loom/src/units/request.rs`.
- `dispatch/skeleton-surface.md` sections 2 and 3.
- Worker k1's `units::queue`: `stage_dir`, `is_unit_id`, `UnitKind`, `UnitQueue`, `QueueEntry`, `AttemptEnd`; `loom/src/host_verify/store_fs.rs`: `open_root`, `create_dirs`, `replace_file`, `read_json`; `loom/src/fs/safe_read.rs`: `list_dir_no_follow`, `EntryKind`.
- `loom/src/native_worker/model.rs`: `CancelRequest`, `NativeUnitState`; `loom/src/testrun/mod.rs`: `RunOutcome` (`Copy, Eq`); plan 3's `UnitSpec` and `Lane`.

## What to build

1. `token.rs`. `ClaimToken` of shared-types: `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]`, `#[serde(deny_unknown_fields)]`, options skipped when `None`.
   - `prompt_head(stage_id, unit_id, attempt, brief)` returns exactly `format!("Unit {unit_id}, attempt {attempt}, stage {stage_id}. Your brief: {brief}. Read it in full before anything else.")`.
   - `admitted_dir` and `claimed_dir`: `queue::stage_dir(work_dir, stage_id)?.join("admitted" | "claimed")`.
   - `write(work_dir, stage_id, token)`: refuses a `token.unit_id` that `is_unit_id` rejects (error names it, nothing is created); `create_dirs(root, "units/<stage-id>/admitted")`; then removes `claimed/<unit-id>.json` when it exists, with `unlinkat(.., UnlinkatFlags::NoRemoveDir)` on a no-follow descriptor (an absent file or directory is no error), so a token of an earlier attempt never stands beside the new one; then `replace_file` of `admitted/<unit-id>.json` with pretty JSON and a newline.
   - `admitted` and `claimed`: a private `fn tokens_in(work_dir, stage_id, dir: &str) -> Result<Vec<ClaimToken>>` lists the directory with `list_dir_no_follow` on a descriptor of the state root (an absent directory gives an empty list; a symlinked directory is an `Err`); keeps regular files named `<id>.json` with `is_unit_id(id)`; reads each with `store_fs::read_json` (bound 64 KiB); a token that does not parse is an `Err` naming it; sorted by `unit_id`.
   - The claude-units stubs `claim`, `give_back`, `claimed_at`, `spawn_line`, `admitted_lines` with `todo!("replaced by stage claude-units")` and underscored parameters.
   - At the end `#[cfg(test)] #[path = "token_tests.rs"] mod tests;` (stage claude-units adds its own `token_claim_tests.rs`).
2. `bind.rs` is worker k1's file: write nothing there.
3. `request.rs`: the native-lane surface's section. `check_refusal` is real: `None` for an empty list; `Some("at most 8 --check commands may be given")` above `MAX_FIX_CHECKS`; `Some("--check must be one line of 1 to 1024 bytes")` for a command holding `\n`, `\r` or NUL, blank after trimming, or longer than `MAX_FIX_CHECK_BYTES`; numbers formatted from the constants. `request_unit`: `todo!("replaced by stage dispatch")`. At the end `#[cfg(test)] #[path = "request_check_tests.rs"] mod check_tests;` (stage `dispatch` adds `request_tests.rs`; `request_contract_tests.rs` is declared in `units/mod.rs`, never here).
4. `attempt.rs`: section 3 of the dispatch surface as written. Real: `stray_path(work_dir, stage_id)` = `queue::stage_dir(..)?.join("stray.json")`; `load_stray` reads `units/<stage-id>/stray.json` with `store_fs::read_json::<Vec<String>>` bounded by `MAX_RECORD_BYTES` (absent gives an empty list; this replaces the surface's `read_bounded_no_follow`, merge list S8, because it refuses a symlink at every component). Every other function: `todo!("replaced by stage dispatch")`. At the end `#[cfg(test)] #[path = "attempt_stray_tests.rs"] mod stray_tests;`. Create no `attempt_tests.rs` and no `units/attempt/` directory.
5. `decide.rs` and its children: section 2 of the dispatch surface, every constant and type real, every function `todo!("replaced by stage dispatch")`. `decide.rs` holds the module doc and the five `pub mod` lines; the children live in `loom/src/units/decide/`. Add no test module lines: stage `dispatch`'s main agent adds them.

Each stub names its unread parameters with a leading underscore.

## Tests to write

- `token_tests.rs`: `the_prompt_head_is_byte_exact` (the text of CU1 for `("orders", "w2-store", 2, "docs/b.md")`); `a_written_token_is_listed_as_admitted` (round trip, two tokens sorted); `a_claimed_token_is_listed_as_claimed` (the test renames the file into `claimed/` itself); `writing_a_token_drops_the_claimed_one` (claim by rename, write attempt 2 of the same unit: `claimed` is empty and `admitted` holds attempt 2); `a_unit_id_that_is_no_id_never_enters_a_path` (`write` with `../x` and with `A` errs; nothing exists under the work directory but what was there); `a_symlinked_admitted_directory_is_refused`; `a_file_that_is_no_token_name_is_skipped` (`notes.txt` and `Bad.json` beside one token).
- `request_check_tests.rs`: `no_check_is_accepted`, `eight_checks_are_accepted_and_nine_refused` (exact text), `a_check_of_two_lines_is_refused` (each of `\n`, `\r`, NUL), `a_blank_check_is_refused`, `a_check_of_1024_bytes_is_accepted_and_1025_refused`.
- `attempt_stray_tests.rs`: `no_stray_file_reads_as_no_stray_paths`, `the_stray_file_is_read`, `a_symlinked_stray_file_is_refused`, `a_stage_id_that_is_no_id_is_refused`.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/units/decide/ladder_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::token
cargo test --manifest-path loom/Cargo.toml --lib units::request
cargo test --manifest-path loom/Cargo.toml --lib units::attempt
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

## Traps

- The token directory is read by the spawn guard's process (`loom hook unit-claim`) as well as the daemon: listing never creates a directory.
- `decide/fill.rs` names plan 3's `UnitSpec` (merge list "Conditions"); report its path if it differs.

## Report

Files changed; any name of plan 3 that differs from the surfaces; lines added and deleted outside tests.
