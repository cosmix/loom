Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# b1-dual-spawn: the companion map and the dual start

Stage `contract-beside`, worker `b1-dual-spawn`, lane opus (why: two sessions of one stage under one admission lock; a launch failure of either must leave the other consistent). Builds K1, K3 (the slot), and D1, D2 of the design. Tree read at 3d7d3271f.

## Files you own

- `loom/src/orchestrator/core/companion.rs` (stage `compiled-skeleton` declared `mod companion;` in `orchestrator/core/mod.rs` with a one-line file, and this stage's main agent put stub bodies into it that fail with "replaced by stage contract-beside": replace every stub body; nobody in this stage edits `core/mod.rs`)
- `loom/src/orchestrator/core/orchestrator.rs` (the foundation added the field `contract_sessions`; edit it only if the field is missing)
- `loom/src/orchestrator/core/stage_executor.rs`
- `loom/src/orchestrator/core/stage_spawn.rs`
- `loom/src/orchestrator/core/stage_spawn_signal.rs` (90 lines at d1f0d20c6; the error arm of `generate_agent_signal`)
- `loom/src/orchestrator/core/stage_preflight.rs` (`write_ahead_contract_session`)
- `loom/src/orchestrator/core/spawn_publication_tests.rs`, `loom/src/orchestrator/core/spawn_publication_contract_tests.rs` (their three calls of `mark_agent_executing("alpha", &session.id)` gain the new `AgentKind::Implementation` argument; nothing else changes in them)

Release and retry are b3's (`models/stage/methods.rs`, `commands/stage/skip_retry.rs`), reset is b2's (`commands/stage/state.rs`): each clears `unit_record.contract_session` beside `session`. If a file above is owned by another stage at your base, report it and stop on that file.

## Files you read only

`loom/src/orchestrator/core/session_lifecycle.rs` (b3 edits `insert_active_session`: call it as it is), `loom/src/orchestrator/core/event_handler/contract_phase.rs` (b2 edits it and calls your `retire_contract_session`, `live_contract_session`; you call its `spawn_on_stage_worktree` and `escalate_contract_phase`, which the foundation made visible in `orchestrator::core`), `loom/src/orchestrator/session_registry.rs` (`live_sessions_for_stage_of_type`), `loom/src/verify/contracts/store.rs` (`load_freeze`), `loom/src/models/stage/types.rs` (`Stage.unit_record.contract_session`, declared by stage compiled-skeleton, common.md U6).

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
| `orchestrator/core/stage_spawn_signal.rs` | `generate_agent_signal` | a failed signal calls `block_and_undo_session`, which blocks the stage and clears `stage.session` |
| `orchestrator/core/stage_preflight.rs` | `write_ahead_contract_session`, `validate_stage_sandbox`, `require_stage_hooks` | each blocks the stage on a failure |
| `orchestrator/session_registry.rs` | `live_sessions_for_stage_of_type(work_dir, stage_id, kind)` | the stage's live sessions of one kind from the records on disk; `Err` while a record is too young to judge or cannot be read |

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

// loom/src/orchestrator/core/event_handler/contract_phase.rs, visible in orchestrator::core since the foundation
fn spawn_on_stage_worktree(&mut self, stage: Stage, kind: AgentKind) -> Result<()>;   // reloads the stage, finds its worktree; the caller holds the admission lock
fn escalate_contract_phase(&mut self, stage_id: &str, session_id: &str) -> Result<()>; // the spent budget: human review, both sessions gone
```

You add in `companion.rs`, `pub(super)`: `writer_to_launch(&mut self, stage: &Stage) -> bool`, `writer_launch_failed(&mut self, stage_id: &str, session_id: &str, reason: &str)` and `respawn_missing_writers(&mut self)`, all methods of `Orchestrator`.

`needs_contract_writer` is true for a stage with `plan_version == 2`, `stage_type == StageType::Standard`, non-empty `contracts` and `load_freeze(work_dir, &stage.id)` returning `Ok(None)`. A `load_freeze` error counts as false inside the predicate; `start_worktree_stage` calls `load_freeze` itself first so that an unreadable freeze record still blocks the stage through `block_stranded_stage` with the message "Failed to read the contract freeze record: {error}" (the behaviour `first_agent_kind` has today).

## Steps

1. `companion.rs`: write `needs_contract_writer` as above. `track_contract_session` inserts into `orch.contract_sessions`; it never touches `active_sessions`. `live_contract_session` returns the entry whose id equals `stage.unit_record.contract_session` read through `orch.load_stage`, or `None` when either is absent; it probes no process. `retire_contract_session` removes the map entry and, in one `update_stage` closure, sets `contract_session = None` when it names the retired id; it kills nothing (b2's takedown kills). Mirror the module's other `Orchestrator` helpers for the `update_stage` call.
2. `writer_to_launch(stage)`, the one test before every writer launch, called with the stage's admission lock held. It is false unless `needs_contract_writer` holds. It is false when `live_contract_session` is `Some`. Otherwise it reads `live_sessions_for_stage_of_type(work_dir, stage_id, SessionType::Contract)`: an `Err` is false (the next tick asks again); a live writer the daemon does not hold is tracked with `track_contract_session`, named in `contract_session` through `update_stage`, and the answer is false; an empty list is true. Without it a stage session that is replaced, or a restarted daemon, would start a second writer beside a live one.
3. `stage_spawn.rs`: delete `first_agent_kind`. Call `cleanup_stale_recovery_signals` for an Implementation spawn only: a stage session may run under a `recovery-` id, and a writer's spawn would delete that session's signal. Extend `mark_agent_executing` with a parameter `kind: AgentKind`. For `AgentKind::Implementation` it does what it does today. For `AgentKind::Contract` the locked closure sets `current.unit_record.contract_session = Some(session_id.to_string())` and nothing else, and only while the status is Executing or WaitingForInput; for any other status it refuses, the write-ahead record is dropped and the result is `Ok(None)`, uncharged. It never calls `try_mark_executing` or `begin_attempt`, never looks at `held`, and leaves the graph node alone: a writer replaced while the stage waits for the operator must not end that wait. Update the one caller in `spawn_stage_agent`. In `record_spawned_agent`, route a Contract spawn to `track_spawned_session` as today (b3 makes the insert gate send a Contract session to the companion map) and skip the worktree, base and `active_worktrees` updates (the Implementation spawn made them). `spawn_stage_agent` reads `outgoing_session_id` from `stage.session`; for a Contract spawn pass `stage.unit_record.contract_session.clone()` instead. `spawn_stage_agent` and `mark_agent_executing` are close to the 50-line limit (d1f0d20c6): put the kind branches in small private helpers. The file ends near 360 lines and needs no split.
4. A writer that cannot be launched never blocks the stage and never touches `stage.session`: a live stage session works in it. `writer_launch_failed(stage_id, session_id, reason)` prints one line, removes the write-ahead record (`discard_write_ahead_record`) and the signal, and charges the budget once with `contract_budget::charge_contract_respawn`; `Some` clears `contract_session` when it names the session, `None` calls `escalate_contract_phase(stage_id, session_id)`. Every failure of a Contract launch goes there, and today each of these blocks the stage instead:
   - `write_ahead_contract_session` (`stage_preflight.rs`): take the `Session` its one caller, the Contract spawn, built with `Session::new_contract` and return `Result<()>`, block nothing: the failure path then has the id;
   - the sandbox and hook checks: `validate_stage_sandbox` and `require_stage_hooks` keep their signatures and their Implementation callers; for a Contract spawn call what they wrap (`sandbox::preflight::resolve_spawn_policy`, `install_required_hooks`) and pass the error on;
   - `generate_agent_signal` (`stage_spawn_signal.rs`): branch on `kind` in the error arm;
   - `launch_agent`: the failed backend spawn;
   - `record_spawned_agent`: a record that cannot be saved; kill the spawned agent through the backend first.
5. `stage_executor.rs`, `start_worktree_stage`: after the pre-spawn gates, for a stage whose version, type and contracts give it a contract phase, call `load_freeze`; on `Err` block through `block_stranded_stage` and return `Deferred`. Launch the stage session first: `spawn_stage_agent(stage, worktree.clone(), Some(base), AgentKind::Implementation)`. When the disposition is not `Launched`, return it and launch no writer. When it is `Launched`, reload the stage and, when `needs_contract_writer(&stage, &work_dir)` and `writer_to_launch(&stage)` hold, call `spawn_stage_agent(reloaded, worktree, None, AgentKind::Contract)`. The writer's disposition does not change the returned value.
6. `respawn_missing_writers`: for every graph node with status Executing or WaitingForInput, load the stage and skip it unless `needs_contract_writer` holds; take `crate::fs::stage_admission::lock_for_daemon` (a held lock skips the stage this tick, uncharged); load the stage again under the lock and go on only while its FILE says Executing or WaitingForInput, `stage.session` is set and `writer_to_launch` holds; then `spawn_on_stage_worktree(stage, AgentKind::Contract)`. The graph node can lag the file inside one tick: `dispute_refused_freezes` runs just before and may have moved the stage to NeedsAdjudication. The launch itself is uncharged; a failed one is charged by step 4, so a writer that can never start reaches human review after the budget. One stage's error is logged and does not stop the loop. b2 wires the call in `run.rs`; do not edit `run.rs`.
7. Remove `first_agent_kind` from every doc comment that names it (`rg -n first_agent_kind loom/src`).

## Tests

All in `companion.rs` under `#[cfg(test)] mod tests` (extract to `companion_tests.rs` when the file passes 400 lines), reusing the harness of `orchestrator/core/event_handler/contract_phase_tests.rs` (`handoff_work_dir`, `manual_orchestrator`, `v2_stage`, `track_worktree`; copy what you need into your own test module; `contract_phase_tests.rs` is b2's file and you never edit it).

No backend can be faked: `Orchestrator.backend` is the concrete `Arc<TmuxBackend>`, and manual mode returns before the spawn, so a test counts session records on disk, not spawns. For a failing launch add to `stage_spawn.rs` a `#[cfg(test)]` thread-local `Cell<Option<AgentKind>>`, read at the top of `launch_agent` ahead of the manual branch: a launch of that kind takes the failure path. Reset it on drop.

| Test | Asserts | Rejects |
| --- | --- | --- |
| `needs_writer_only_while_unfrozen` | true for v2 Standard with contracts and no `freeze.json`; false after `write_test_freeze`; false for `plan_version == 1`, for a non-Standard stage, and for a stage with no contracts | a predicate that ignores the freeze or the stage type |
| `writer_launch_failure_keeps_stage_session` | with the Contract launch failing, after `start_stage`: the stage is Executing, `stage.session` is set and tracked, `contract_session` is None, no Contract record is left on disk, `attempts_spent` is 1 | tearing the stage down on a writer failure; an uncharged failure |
| `a_writer_that_never_starts_reaches_human_review` | the same with `respawn_missing_writers` called until the budget is spent: NeedsHumanReview, `session` and `contract_session` None | a retry on every tick that is never charged |
| `stage_launch_failure_launches_no_writer` | with the Implementation launch failing no Contract record exists and `contract_session` is None | launching the writer first or regardless |
| `a_live_writer_is_tracked_and_not_doubled` | a live Contract record of the stage (`write_test_pid_identity` with the test process) that no map holds, beside an Executing stage with a stage session and `contract_session` None: `respawn_missing_writers` tracks and names the live writer and writes no second Contract record. Do not drive `start_stage` here: until stage contract-liveness changes `session_adoption.rs`, a queued stage beside a live writer adopts the writer | a second writer beside a live one after a restart |
| `a_writer_launch_keeps_the_stage_sessions_recovery_signal` | a queued stage whose `session` is `recovery-<stage>-<8 hex>-<digits>` with that signal file on disk: after `start_stage` both sessions are named and the recovery signal file still exists | a cleanup keyed on the writer's id |
| `a_missing_writer_of_a_waiting_stage_keeps_the_wait` | a WaitingForInput stage with a stage session and no writer: `respawn_missing_writers` fills `contract_session`, the status stays WaitingForInput and `attempt_started_at` is unchanged | a writer launch that ends the stage session's wait |
| `a_stage_that_left_executing_gets_no_writer` | the graph node is Executing, the file says NeedsAdjudication: no record is written and the file is unchanged | a launch decided on the graph node alone |
| `retire_contract_session_clears_both_handles` | after `track_contract_session` plus the stage update, `retire_contract_session` leaves `live_contract_session` None, `contract_session` None and `session` unchanged | a retire that clears `session` or leaves the map entry |

## Checks to run

```bash
cargo build -p loom
cargo test -p loom orchestrator::core::companion
cargo test -p loom orchestrator::core::spawn_publication
cargo test -p loom orchestrator::core::run
cargo test -p loom stage_executor_tests
cargo fmt -p loom -- --check
```

## Traps

- Two sessions share one worktree and one stage id: `active_sessions`, the heartbeat file and the hung latch are keyed by stage id. This stage touches only the slot; the other keys belong to stage contract-liveness.
- `mark_agent_executing` writes `session` or `contract_session` for a launch, inside one locked update (design D1); `writer_to_launch` writes `contract_session` for a writer it finds alive.
- An operator hold (`HeldAtLaunch`) defers a stage launch and never a writer's: the stage it belongs to already runs. A held admission lock defers a writer uncharged.
- `run_tests.rs` (not yours, unchanged) drives `run_tick` over an Executing version 2 stage whose `session` is a Contract record and whose stage file one test moves to NeedsAdjudication inside the tick: it stays green through the checks of steps 2 and 6.
- The contract file `event_handler/companion_contract_tests.rs` is frozen and compiled into the lib tests: it uses the names the foundation put in place. Change no pinned signature.
- Foundation stubs say "replaced by stage contract-beside": after your edits none may remain (`rg -n "replaced by stage contract-beside" loom/src`).
- Stage `contract-freeze` and `contract-guard` run beside this one: use no name they build.

## Report back

Files changed; the harness helpers you widened; that `respawn_missing_writers` stands for b2 to wire; any name that moved at the base; anything unresolved.
