Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# b1-dual-spawn: the companion map and the dual start

Stage `contract-beside`, worker `b1-dual-spawn`, lane opus (why: two sessions of one stage under one admission lock; a launch failure of either must leave the other consistent). Builds K1, K3 (the slot), and D1, D2 of the design. Tree read at 3d7d3271f.

## Files you own

- `loom/src/orchestrator/core/companion.rs` (stage `compiled-skeleton` declared `mod companion;` in `orchestrator/core/mod.rs` with a one-line file, and this stage's main agent put stub bodies into it that fail with "replaced by stage contract-beside": replace every stub body; nobody in this stage edits `core/mod.rs`)
- `loom/src/orchestrator/core/orchestrator.rs` (the field `contract_sessions`, if the foundation has not added it)
- `loom/src/orchestrator/core/stage_executor.rs`
- `loom/src/orchestrator/core/stage_spawn.rs`
- `loom/src/orchestrator/core/stage_preflight.rs`
- `loom/src/models/stage/methods.rs` (one line in `Stage::release_session`)
- `loom/src/commands/stage/state.rs` (one line in the reset body)
- `loom/src/commands/stage/skip_retry.rs` (one line in the retry body and one in `apply_retry_delta`)
- `loom/src/models/stage/methods_tests.rs`, `loom/src/commands/stage/skip_retry_tests.rs` (the two tests of the table below)
- `loom/src/orchestrator/core/spawn_publication_tests.rs`, `loom/src/orchestrator/core/spawn_publication_contract_tests.rs` (their three calls of `mark_agent_executing("alpha", &session.id)` gain the new `AgentKind::Implementation` argument; nothing else changes in them)

Retry and reset do not live in `stage_preflight.rs` at 3d7d3271f: they clear `stage.session` in the three files above. `stage_preflight.rs` holds `write_ahead_contract_session`; edit it only if the new start path needs a change there. If a file above is owned by another stage at your base, report it and stop on that file.

## Files you read only

`loom/src/orchestrator/core/session_lifecycle.rs` (b3 edits `insert_active_session`: call it as it is), `loom/src/orchestrator/core/event_handler/contract_phase.rs` (b2 edits it and calls your `retire_contract_session`, `live_contract_session`), `loom/src/verify/contracts/store.rs` (`load_freeze`), `loom/src/models/stage/types.rs` (`Stage.unit_record.contract_session`, declared by stage compiled-skeleton, common.md U6).

## Code map (read at 3d7d3271f)

| File | Symbol | Today |
| --- | --- | --- |
| `orchestrator/core/stage_spawn.rs` | `AgentKind` (enum, Implementation and Contract) | the kind a spawn runs as |
| same | `Orchestrator::first_agent_kind(&mut self, &Stage) -> Option<AgentKind>` | returns Contract while a v2 Standard stage with contracts has no freeze, else Implementation; blocks the stage and returns None when `load_freeze` errors |
| same | `spawn_stage_agent(stage, worktree, base, kind)` | write-ahead record, `mark_agent_executing`, sandbox and hooks checks, signal, `launch_agent`, `record_spawned_agent`; returns `StartDisposition` |
| same | `write_ahead_agent_session` | Implementation: `write_ahead_session`; Contract: `write_ahead_contract_session` |
| same | `mark_agent_executing(stage_id, session_id)` | one locked `update_stage`: `try_mark_executing`, `begin_attempt` unless already Executing, `assign_session(session_id)` |
| same | `record_spawned_agent` | saves the session, sets worktree and base, then `track_spawned_session` and `active_worktrees.insert` |
| `orchestrator/core/stage_executor.rs` | `start_worktree_stage(stage)` | resolves the worktree, runs `pre_spawn_gates_passed`, calls `first_agent_kind`, then one `spawn_stage_agent` |
| `orchestrator/core/orchestrator.rs` | field `active_sessions: HashMap<String, Session>` (:95), initialised in `Orchestrator::new` (:201) | the stage session per stage id |
| `orchestrator/core/session_lifecycle.rs` | `track_spawned_session`, `insert_active_session` | refuse a second live session under one stage id and block the stage |
| `models/stage/methods.rs` | `Stage::assign_session`, `Stage::release_session` | set and clear `session` |
| `commands/stage/state.rs` | the reset body | `stage.session = None;` after the comment "Cleared in both soft and hard resets" |
| `commands/stage/skip_retry.rs` | retry body, `apply_retry_delta` | `stage.session = None;` then, in the delta, `current.session = planned.session.clone();` |

Read the map again at the stage base before the first edit, anchor every edit by symbol or sentinel phrase, never by line number, and report a name that moved.

## Pinned signatures

```rust
// loom/src/orchestrator/core/companion.rs
pub(crate) fn needs_contract_writer(stage: &Stage, work_dir: &Path) -> bool;
pub(crate) fn track_contract_session(orch: &mut Orchestrator, stage_id: &str, session: Session);
pub(crate) fn retire_contract_session(orch: &mut Orchestrator, stage_id: &str) -> anyhow::Result<()>;
pub(crate) fn live_contract_session<'a>(orch: &'a Orchestrator, stage_id: &str) -> Option<&'a Session>;
// Orchestrator field, beside active_sessions
pub(super) contract_sessions: HashMap<String, Session>,
```

`needs_contract_writer` is true for a stage with `plan_version == 2`, `stage_type == StageType::Standard`, non-empty `contracts` and `load_freeze(work_dir, &stage.id)` returning `Ok(None)`. A `load_freeze` error counts as false inside the predicate; `start_worktree_stage` calls `load_freeze` itself first so that an unreadable freeze record still blocks the stage through `block_stranded_stage` with the message "Failed to read the contract freeze record: {error}" (the behaviour `first_agent_kind` has today).

## Steps

1. `companion.rs`: write `needs_contract_writer` as above. `track_contract_session` inserts into `orch.contract_sessions`; it never touches `active_sessions`. `live_contract_session` returns the entry whose id equals `stage.unit_record.contract_session` read through `orch.load_stage`, or `None` when either is absent. `retire_contract_session` removes the map entry and, in one `update_stage` closure, sets `contract_session = None` when it names the retired id; it kills nothing (b2's takedown kills). Mirror the module's other `Orchestrator` helpers for the `update_stage` call.
2. `orchestrator.rs`: field `contract_sessions: HashMap<String, Session>` beside `active_sessions`, initialised `HashMap::new()` in `Orchestrator::new`. Skip if the foundation added both.
3. `stage_spawn.rs`: delete `first_agent_kind`. Extend `mark_agent_executing` with a parameter `kind: AgentKind`: for `AgentKind::Implementation` it calls `assign_session` as today; for `AgentKind::Contract` it writes `current.contract_session = Some(session_id.to_string())` and leaves `session` alone. Both stay inside the one locked `update_stage` closure; `try_mark_executing` and `begin_attempt` run only when the stage is not already Executing (the second spawn of a pair finds it Executing). Update the one caller in `spawn_stage_agent`. In `record_spawned_agent`, route a Contract spawn to `companion::track_contract_session` and skip `track_spawned_session` and the `active_worktrees.insert` (the Implementation spawn inserted it). `spawn_stage_agent` reads `outgoing_session_id` from `stage.session`; for a Contract spawn pass `stage.unit_record.contract_session.clone()` instead.
4. `stage_executor.rs`, `start_worktree_stage`: after the pre-spawn gates, call `load_freeze`; on `Err` block through `block_stranded_stage` and return `Deferred`. Launch the stage session first: `spawn_stage_agent(stage, worktree.clone(), Some(base), AgentKind::Implementation)`. When the disposition is not `Launched`, return it and launch no writer. When it is `Launched` and `needs_contract_writer(&stage, &work_dir)` holds, reload the stage and call `spawn_stage_agent(reloaded, worktree, None, AgentKind::Contract)`. A writer disposition other than `Launched` does not change the returned value: the stage session runs. Charge the failed writer launch to the budget with `contract_budget::charge_contract_respawn(&work_dir, stage_id)` once; when it returns `None` call b2's `escalate_contract_phase`-equivalent through `request_contract_review` inside `update_stage` (see `contract_budget.rs`).
5. A stage that is already Executing with a live stage session and no live writer, with `needs_contract_writer` true, gets its writer from the next tick: add `respawn_missing_writers(&mut self)` to `companion.rs` (an `impl Orchestrator` block, `pub(super)`), which walks `graph` nodes with status Executing, loads each stage, and for those with `needs_contract_writer` true and no `live_contract_session` calls `spawn_stage_agent(.., AgentKind::Contract)` under the stage admission lock `crate::fs::stage_admission::lock_for_daemon`, uncharged. Call it from `run.rs` is b2's file: report the name and b2 wires it in the place where `hand_off_frozen_contract_phases` is removed. Do not edit `run.rs`.
6. Retry and reset: `Stage::release_session` also sets `contract_session = None`; the reset body in `commands/stage/state.rs` and the retry body in `commands/stage/skip_retry.rs` also set `contract_session = None`; `apply_retry_delta` also sets `current.contract_session = planned.contract_session.clone()`.
7. Remove `first_agent_kind` from every doc comment that names it (`rg -n first_agent_kind loom/src`).

## Tests

All in `companion.rs` under `#[cfg(test)] mod tests` (extract to `companion_tests.rs` when the file passes 400 lines), reusing the harness of `orchestrator/core/event_handler/contract_phase_tests.rs` (`handoff_work_dir`, `manual_orchestrator`, `v2_stage`, `track_worktree`; copy what you need into your own test module; `contract_phase_tests.rs` is b2's file and you never edit it).

| Test | Asserts | Rejects |
| --- | --- | --- |
| `needs_writer_only_while_unfrozen` | true for v2 Standard with contracts and no `freeze.json`; false after `write_test_freeze`; false for `plan_version == 1`, for a non-Standard stage, and for a stage with no contracts | a predicate that ignores the freeze or the stage type |
| `writer_launch_failure_keeps_stage_session` | with a backend that fails a Contract spawn only, after `start_stage`: `stage.session` is set and tracked, `contract_session` is None, `attempts_spent` is 1 | tearing the stage down on a writer failure; an uncharged failure |
| `stage_launch_failure_launches_no_writer` | a failing Implementation spawn records zero Contract spawns and leaves `contract_session` None | launching the writer first or regardless |
| `retire_contract_session_clears_both_handles` | after `track_contract_session` plus the stage update, `retire_contract_session` leaves `live_contract_session` None, `contract_session` None and `session` unchanged | a retire that clears `session` or leaves the map entry |
| `release_session_clears_the_writer_too` (in `models/stage/methods.rs` tests or its existing test file) | `Stage::release_session` sets both fields None | a stale writer id surviving a release |
| `retry_clears_contract_session` (in `commands/stage/skip_retry_tests.rs`; report that you edited it) | after retry of a stage with both ids set, both are None | a stale writer id surviving retry |

If the harness fakes no per-kind spawn failure, add the smallest per-kind failure switch to the fake backend used by those tests and report it.

## Checks to run

```bash
cargo build -p loom
cargo test -p loom companion::tests
cargo test -p loom skip_retry
cargo test -p loom stage_executor_tests
cargo fmt -p loom -- --check
```

## Traps

- Two sessions share one worktree and one stage id: `active_sessions`, the heartbeat file and the hung latch are keyed by stage id. This stage touches only the slot; the other keys belong to stage contract-liveness.
- `mark_agent_executing` is the only writer of `session` and `contract_session`; both stay inside one locked update (design D1).
- A held admission lock defers a launch uncharged: `HeldAtLaunch` returns `Deferred` from `mark_agent_executing`; the writer's deferral must not be charged either.
- Foundation stubs say "replaced by stage contract-beside": after your edits none may remain (`rg -n "replaced by stage contract-beside" loom/src`).
- Stage `contract-freeze` and `contract-guard` run beside this one: use no name they build.

## Report back

Files changed; the harness helpers you widened; the name you gave `respawn_missing_writers` for b2 to wire; any name that moved at the base; anything unresolved.
