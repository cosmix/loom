Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `native-lane/skeleton-surface.md` first.

# native-lane / r1-queue-readers

Lane: agy helium, effort high; common.md rule 13 binds you (deletions with listed targets), about 25 minutes. Wave 1: starts in one message with u1, c1 and g2. Your tree compiles alone: you only remove readers and tests of the native queue; the items stay until worker m1 deletes them in wave 3.

## Goal

Item NL3, part one. Every reader of the native queue outside its definitions goes: `Phase::Queued` arms, `NativeUnitState.after` reads, the tests that build queued records with `create_queued_invocation`, `Predecessor`, `NativeEvent::{Queued, Dequeued}` or `advance_queues`.

## Files you own

Native lane:
- `loom/src/native_worker/runner_recover.rs`, `runner_repair.rs`, `runner_repair_tests.rs`
- `loom/src/native_worker/runner_tests.rs`, `store_tests.rs`, `model_tests.rs`, `index_tests.rs`
- `loom/src/native_worker/supervisor/claim_tests.rs`
- `loom/src/orchestrator/signals/format/codex_native.rs` (the two test lines only; already changed at the current tree, see item 9)

Outside the territory of `common.md`, moved here by the plan:
- `loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs`, `tokens_jobs_tests.rs`
- `loom/src/commands/subagents/wait/native.rs`, `wait/native_tests.rs` (in native-lane's territory by `common.md`)
- `loom/tests/queued_native_wait_contracts.rs` (deleted)

## The deletions (read each range again at the stage base; anchor by symbol or the quoted text)

1. `runner_recover.rs`, in the pass over a stage's units: the three lines `if state.phase == Phase::Queued { continue; // no supervisor yet: \`runner_chain\` owns a queued record }`. Drop `Phase` from the imports only if nothing else uses it.
2. `runner_repair.rs`, `no_writer_remains`: delete `if state.phase == Phase::Queued { return true; }`; its doc keeps the claim rule only: `A record with no claim is gone once it has been startable for CLAIM_GRACE (counted from the folded startable_since) and the daemon tombstones it.`; drop `Phase` from the import.
3. `runner_repair_tests.rs`: delete `old_queued_behind_success`, `dequeues`, `folded`, `a_torn_dequeue_of_an_old_queued_unit_is_dropped_and_the_unit_starts_once`, `a_just_dequeued_old_record_with_a_torn_tail_is_not_tombstoned` and the imports only they used (`advance_queues`, `Predecessor`, `create_queued_invocation`, `Phase` if unused).
4. `runner_tests.rs`: delete `queued_after`, `unit_b`, `old_queued_record_is_not_settled_as_lost`, `dequeued_record_is_spawned_by_the_same_tick`.
5. `store_tests.rs`: delete `queued_invocation_is_published_with_its_predecessors`; `codex_record_files_carry_no_provider_key` and `agy_record_files_carry_the_provider_key` create their record with `create_invocation` (drop the `after` vectors).
6. `model_tests.rs`: delete `codex_queued_event_line_is_unchanged`.
7. `index_tests.rs`: delete `queued`, `fold_queued_then_dequeued`, `queued_then_terminal_is_terminal`, `a_late_queued_record_never_lowers_the_phase`.
8. `supervisor/claim_tests.rs`: replace the four chained tests by two over `create_invocation`: `an_admitted_record_awaits_its_supervisor` (`admitted_manifest` gives the manifest) and `a_record_past_admission_is_refused` (append `BoundaryCreated`; the error says `not in the admitted state`). Module doc: `The admitted-record check against records the real store writes.`
9. `codex_native.rs`: nothing to do. Its test module already imports only `NATIVE_DEADLINE_SECS` (the fixed cap is gone). Do not edit the file (the doctrine stage owns its text).
10. `tokens_jobs.rs`, `state_text`: delete the `Phase::Queued` arm and its comment, and the words `time spent queued for a queued one` from the function's doc; `tokens_jobs_tests.rs`: delete `queued_job_reads_queued`.
11. `wait/native.rs`: in `outcome_for` delete the queued early return and its comment; delete the function `queued_after`; in `active_progress` set `queued_after: Vec::new()`, and give the field the doc `Always empty: the native lane holds no queued unit. Left for plan 5 with wait/mod.rs's queued line.` The field stays because `wait/mod.rs` and `wait/output.rs` read it and stage `claude-units` owns them.
12. `wait/native_tests.rs`: delete `seed_queued`, `queued_unit_is_active_without_a_stall_clock`, `predecessor_cancel_maps_to_cancelled`, `queued_progress_line_names_predecessors` and the imports only they used.
13. Delete `loom/tests/queued_native_wait_contracts.rs` (81 lines; an auto-discovered test target, no `Cargo.toml` entry).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::runner
cargo test --manifest-path loom/Cargo.toml --lib native_worker::store
cargo test --manifest-path loom/Cargo.toml --lib native_worker::model
cargo test --manifest-path loom/Cargo.toml --lib native_worker::index
cargo test --manifest-path loom/Cargo.toml --lib native_worker::supervisor::claim
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait::native
cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::codex_native
```

The crate's test build compiles only once c1 and g2 have both returned (they reshape the relay payload together); until then check with `cargo check --manifest-path loom/Cargo.toml --lib --profile test` and read errors in their files as theirs.

## Traps

- Delete only: no new behaviour. The definitions (`Phase::Queued`, the events, `Predecessor`, `create_queued_invocation`, `runner_chain.rs`) stay until m1.
- `runner_recover.rs` and `store.rs` sit near 400 lines; you only shrink them.
- `chain_contract_tests.rs`, `admission_tests.rs` and `runner_chain_tests.rs` are d1's and m1's: they may fail while the queue's readers are gone; they are deleted or rewritten later in the stage.

## Report

Files changed with lines deleted per file; the commands above and their results; production lines deleted (expected about 25); any reader of the queue you found that this list misses, with file and line.
