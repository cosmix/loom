Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `native-lane/skeleton-surface.md` first.

# native-lane / m1-queue-delete

Lane: agy helium, effort high; common.md rule 13 binds you (deletions with listed targets), about 15 minutes. Wave 3: spawned when d1 has returned. After r1 and d1 nothing outside the files below names the native queue, so your deletion leaves a compiling tree.

## Goal

Item NL3, the definitions. The unit queue is the only place a unit waits (D4.1), so the native lane's own queue goes (the fixed cap `MAX_ACTIVE_PER_STAGE` is already gone from the tree): `MAX_QUEUED_PER_STAGE`, `MAX_PREDECESSORS`, `Phase::Queued`, `NativeEvent::{Queued, Dequeued}`, `Predecessor`, `NativeUnitState.after`, `create_queued_invocation`, `runner_chain.rs` with the queued settlement at daemon stop, and the chained branch of the supervisor's claim check.

## Files you own

- `loom/src/native_worker/ids.rs`, `model.rs`, `store.rs`, `index_fold.rs`, `runner.rs`
- `loom/src/native_worker/runner_chain.rs` (deleted, 215 lines), `runner_chain_tests.rs` (deleted, 316 lines)
- `loom/src/native_worker/supervisor/claim.rs`
- `loom/src/commands/subagents/wait/native_contract_tests.rs` (one field line; moved here from stage `claude-units`)
- `loom/src/native_worker/index_jobs.rs` (one comment line; outside the territory of `common.md`, moved here)

## The change (read each file again at the stage base; anchor by symbol)

1. `ids.rs`: delete `MAX_QUEUED_PER_STAGE`, `MAX_PREDECESSORS` with their doc lines.
2. `model.rs`: drop the two names from the `pub use super::ids::{..}` list; delete `Phase::Queued` and its doc; delete `NativeEvent::Queued` and `NativeEvent::Dequeued` with their docs; delete `Predecessor`; delete `NativeUnitState.after` and its doc; the doc of `startable_since` becomes `When the unit could first start: manifest.created_at.` Keep `startable_since`: `runner_recover.rs`, `runner_repair.rs`, `index_jobs.rs` and the status view read it. Keep `Throttled`, `throttle`, `children`, `NativeChild`, the `Usage` event's `child` and the manifest's `subagents` and `subagents_off` (the skeleton's); `impl NativeEvent` may sit in a sibling file by then.
3. `index_fold.rs`: delete `after: Vec::new()`; in `event_phase` delete the `Dequeued` arm and map every other event to `Phase::Admitted` (the lowest phase; the fold starts there, so `max` leaves the phase alone), with the doc `Events that move no phase map to Admitted, the lowest, so the fold's max leaves the phase alone.`; in `apply_event` delete the `Queued` arm with its comment and the `Dequeued` arm. The skeleton's `Throttled` and `Child` arms, the `Terminal` arm's child settlement and `fold_child` stay.
4. `store.rs`: delete `create_queued_invocation`; fold `create_with` into `create_invocation` (no `queued` parameter, no predecessor loop, no `Queued` append); drop `Predecessor` and any import left unused.
5. `runner.rs`: delete `#[path = "runner_chain.rs"] mod chain;`, the `advance_queues` loop in `tick`, the `cancel_queued` loop in `cancel_all`; the doc of `tick` becomes `One pass: reap exited children, settle lost supervisors and start the admitted invocations. Never fails; every error is logged and the affected invocation is looked at again next tick.` Delete `runner_chain.rs` and `runner_chain_tests.rs`. Nothing else needs `cancel_queued`: no native record waits once the chain is gone; a unit waiting in the unit queue at a daemon stop stays `waiting` in its queue file, which the next daemon reads (DP2).
6. `supervisor/claim.rs`: `awaits_supervisor` accepts exactly `[Admitted]`; doc `Whether a journal is one no supervisor has started on: [Admitted].`
7. `wait/native_contract_tests.rs`: delete the `after: Vec::new(),` line of its `NativeUnitState` literal; the skeleton's `children: Vec::new(),` stays.
8. `index_jobs.rs`: the comment `// Time spent queued does not count against the deadline.` goes. Leave every other line: the skeleton's `NativeUsage.child` and its fill in `usage_in` belong to stage `native-subagents`. No file of this stage prints a child's usage: `usage_in` is read by `commands/usage/native_threads.rs` (`loom usage`), outside this stage; the job view (`status/data/codex_jobs.rs`, the TUI's `tokens_jobs.rs`) carries no usage.

## Check before reporting

```bash
rg -n "MAX_ACTIVE_PER_STAGE|MAX_QUEUED_PER_STAGE|MAX_PREDECESSORS|create_queued_invocation|Predecessor|Phase::Queued|NativeEvent::Queued|Dequeued|runner_chain|cancel_queued" loom/src loom/tests --glob '!**/fixtures/**'
cargo test --manifest-path loom/Cargo.toml --lib native_worker
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents
wc -l loom/src/native_worker/model.rs loom/src/native_worker/store.rs
```

The `rg` prints nothing. A hit in a file you do not own is reported, never edited.

## Traps

- `MessageState::Queued`, `StageStatus::Queued`, `JobState::Queued` and `SortPhase::Queued` are other types; leave them.
- `Phase` keeps `PartialOrd, Ord` and its order; `model_tests.rs::phase_orders_by_declaration` still holds.
- A journal written before this merge that holds a `queued` event no longer parses (`deny_unknown_fields` on the tagged enum). No reader for it is added (common.md rule 6).

## Report

Files changed with lines deleted per file; the commands above and their results; production lines deleted (expected about 85, plus 215 for `runner_chain.rs`).
