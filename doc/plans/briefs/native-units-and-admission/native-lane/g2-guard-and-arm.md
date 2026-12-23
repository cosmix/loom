Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `native-lane/skeleton-surface.md` first.

# native-lane / g2-guard-and-arm

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Wave 1: starts in one message with u1, c1 and r1. You and c1 compile only together: c1 reshapes `WorkerControlPayload::Start` to the shape below; you rewrite its consumer. Neither of you carries a check of its own in the plan; the main agent compiles and runs the checks below when both have returned. While you work, `cargo check --manifest-path loom/Cargo.toml --lib --profile test` may show errors in `native_start.rs` or `payload.rs`: they are c1's edit not yet in the tree.

## Goal

Item NL4, the guard and the daemon. The relay guard pins the new spelling of `loom subagents start`; the daemon's `Start` arm hands the request to `units::request::request_unit` under the owner and Executing checks it has today.

## Files you own

- `loom/src/hooks/guard/relay/control_subagents/grammar.rs`, `mod.rs`, `tests.rs`, `provider_contract_tests.rs`
- `loom-hooks/tests/loom-control-subagents.sh` (stage `claude-units` owns `loom-hooks/**`; the plan moves this one file here)
- `loom-hooks/tests/loom-relay-kinds.sh` (one line: `SUB_START` builds `loom subagents start --unit-id u1 --brief /w/brief.md --mechanical` in place of the removed `--provider`, `--model` and `--effort`; the classifier `loom-hooks/_relay_kinds.sh` keys on the subcommand alone, so every expected kind stays as it is)
- `loom/src/orchestrator/core/inbox_drain/worker_control.rs`, `worker_control_tests.rs`

Read-only: `control_subagents/fix_request_contract_tests.rs` (frozen contracts; the skeleton declared it in `mod.rs`), `detect.rs`.

## The payload c1 writes

```rust
Start {
    unit_id: String,
    brief_path: PathBuf,
    brief_sha256: String,
    mechanical: bool,
    check: Vec<String>,
},
```

## Read first (at 3d7d3271f; read again at the stage base, anchor by symbol)

- `grammar.rs`: `pin`, `parse_flags` (the `FLAG` regex consumes ` --flag value` and leaves the following space), `REPEATABLE_FLAG`, `START_FLAGS`, `validate_start`, `validate_after`, `need_word`, `need_path`, `is_identifier`.
- `control_subagents/mod.rs`: the not-pinned reason text `loom subagents start|message|cancel followed by --flag value pairs`.
- `worker_control.rs`: `apply_worker_control`, `checked_stage` (owner via `require_owner`, Executing for a Start and an AmendUnit), `apply_start_payload`, `apply_amend_payload`, `apply_start`, `apply_running`.
- The skeleton's `crate::units::request::{request_unit, FixRequest, check_refusal, MAX_FIX_CHECKS}` and `crate::units::queue::is_unit_id`.

## The change

1. `grammar.rs`: `START_FLAGS` becomes `["--unit-id", "--brief", "--check"]`; `REPEATABLE_FLAG` becomes `"--check"`; a new `BARE_FLAGS: &[&str] = &["--mechanical"]`, allowed for `start` only. In `parse_flags`, before the `FLAG` match, accept ` --mechanical` when what follows is empty or starts with a space: store it in the flag map with an empty unquoted value, refuse a second one with `flag --mechanical given twice`, and leave the following space in `rest`. A value after it (`--mechanical yes`) then fails as trailing text. `validate_start`: `--unit-id` unquoted and `is_unit_id` (`--unit-id must be a unit id (lower-case letters, digits and -, at most 64)`); `need_path(flags, "--brief")`. Replace `validate_after` by `validate_checks(values)`: any value quoted or not, `check_refusal` of their texts gives the error. Delete the `MAX_PREDECESSORS` import and `is_native_worker`'s use by start (message and cancel keep it). Keep every function under 50 lines.
2. `control_subagents/mod.rs`: the reason text becomes `loom subagents start|message|cancel followed by --flag value pairs (start also takes a bare --mechanical) and at most one trailing 2>&1`.
3. `worker_control.rs`: the `Start` arm builds `FixRequest { unit_id, brief_path, brief_sha256, mechanical, check }` and calls `request_unit(work_dir, &stage, &record.id, &request)`; `Ok(id)` gives the ledger note `fix unit <id> queued on Claude`. Delete `apply_start_payload`, `apply_start`, the `admit_start`, `unit_list`, `AdmissionOutcome` and `StartRequest` imports. The Executing refusal becomes `stage '<id>' is <status>, not Executing; a fix unit is requested only while its stage runs`. The lock, the reload under the lock and `apply_running` stay. The `AmendUnit` arm (`loom stage units amend`: `apply_amend_payload`, `unit_amend`, its `checked_stage` rule) and its tests stay untouched. File doc: `Apply stage-session worker commands while holding stage admission: a fix request, a unit claim amend, and messages and cancels to native workers.`

## Tests

- `control_subagents/tests.rs`: `START` becomes `loom subagents start --unit-id parser-1 --brief /w/doc/brief.md`; delete `AGY_START`; the reordered case becomes `--check 'cargo test x' --brief '/w/doc/my brief.md' --unit-id u2 --mechanical`. `start_flag_cases`: `--provider codex`, `--model m`, `--effort high` and `--after codex:a` are each `unknown flag`; `Parser-1` and `parser.1` fail the unit id; `--mechanical yes` fails as trailing text; `--mechanical --mechanical` is `given twice`; a relative and a `..` brief fail; missing `--brief` is `missing --brief`. Replace `guard_allows_repeated_after` by `guard_allows_mechanical_and_repeated_checks` (eight checks pin) and `guard_refuses_bad_after` by `guard_refuses_bad_checks` (nine checks; `--check ''`). The quoted-mention case keeps its text.
- `provider_contract_tests.rs` (a frozen contract file of an earlier plan; editing it is an expected integrity event): the start constant loses `--provider`, `--model`, `--effort` and `--after`; the test pins that start and the agy message, and refuses the start with `--provider agy` added (`unknown flag --provider`). Rename nothing.
- `loom-control-subagents.sh`: `START=" --unit-id parser-1 --brief /w/doc/brief.md"`; `REORDERED` as in the Rust test; delete `AGY_START` and `allow_agy_start`; add `allow_start_mechanical_and_checks`; replace `block_provider_not_codex` and `block_provider_not_codex_or_agy` by `block_removed_provider_flag` and `block_removed_after_flag`; `block_duplicate_flag` uses `--brief /w/x.md`; `block_missing_flag` becomes `loom subagents start --unit-id u1`; `block_bad_unit_id` uses `Parser-1`. The quoted mention `echo "loom subagents start --provider codex"` stays silent.
- `worker_control_tests.rs`: `start_payload` and `prepared_start` build the new shape. Delete `start_admits_then_repeats` and `queued_start_ledger_note`: the success path runs `request_unit`, a stub until stage `dispatch` merges. Keep `a_held_stage_lock_refuses_and_asks_to_repeat`, `a_session_that_does_not_own_the_stage_is_refused` and `a_start_for_a_stage_that_left_execution_is_refused` (assert `not Executing` and `a fix unit is requested only while its stage runs`): each refuses before `request_unit`. `decodes_worker_start` uses the new wire (`mechanical`, `check`); add `a_start_naming_a_provider_does_not_decode`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::worker_control
bash loom-hooks/tests/loom-control-subagents.sh
rustfmt --edition 2021 --check loom/src/hooks/guard/relay/control_subagents/grammar.rs loom/src/orchestrator/core/inbox_drain/worker_control.rs
```

These are the main agent's checks, run once you and c1 have both returned. Run them yourself only when c1's payload is already in the tree.

## Traps

- `pin` refuses a command over 8192 bytes, and that bound stays: it limits a fix request below eight checks of 1024 bytes.
- The guard never rewrites a call into another; it pins the same flags to the trusted binary. Keep the `updatedInput` shape the shell test asserts.
- A check value is often a quoted command with spaces: the `FLAG` regex already takes `'...'` and `"..."` without `$`, backtick, backslash or `!`.
- Do not call `request_unit` from a test: it is `todo!` until stage `dispatch` merges.

## Report

Files changed with line counts; the commands above and their results; production lines added and deleted (expected about 45 added, 75 deleted); every sentence you saw that names `--provider`, `--after`, `--model` or `--effort` of `start`, with its file.
