Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-liveness`, worker `l1-adoption`, lane opus (why: cross-module invariant, the coherence repair never re-links the stage session to the writer, restart adoption across two maps). Builds K3 for adoption, coherence and restart recovery. Depends on stage `contract-beside` (merged before this stage runs).

## Files you own

- `loom/src/orchestrator/core/session_adoption.rs`
- `loom/src/orchestrator/core/coherence.rs`
- `loom/src/orchestrator/coherence.rs` (holds its own `mod tests`)
- `loom/src/orchestrator/core/orphan_adoption.rs` (restart recovery; 366 lines at 62beb743c, so new code goes into a new module) and `loom/src/orchestrator/core/orphan_adoption/companion.rs` (new: that module)
- `loom/src/orchestrator/core/recovery_sessions.rs`
- `loom/src/orchestrator/core/session_adoption_tests.rs`
- `loom/src/orchestrator/core/coherence_tests.rs`
- `loom/src/orchestrator/core/companion_adoption_tests.rs` (new; declare it with `#[cfg(test)] mod companion_adoption_tests;` in `session_adoption.rs`)
- `loom/src/orchestrator/tests_session_registry_adoption.rs`

## Files you read only

- `loom/src/orchestrator/core/companion.rs` (built by stage `contract-beside`), `loom/src/orchestrator/core/orchestrator.rs`, `loom/src/orchestrator/core/session_lifecycle.rs`, `loom/src/orchestrator/session_registry.rs`, `loom/src/models/stage/mod.rs` (`Stage.unit_record.contract_session`), `doc/plans/briefs/compiled-plans/contract-beside/b1-dual-spawn.md` ("Pinned signatures").

## Code map (read at 62beb743c)

- `core/session_adoption.rs`: `adopt_live_session_if_present(stage_id)` takes `live_worker_sessions`, picks the newest by `created_at`, refuses to adopt over a different tracked `active_sessions` entry (`escalate_adoption_conflict` blocks the stage), then `link_adopted_session_to_stage` (`assign_session`, `try_mark_executing`, `begin_attempt`) and `insert_active_session`. `tracked_incumbent_cleared(stage_id)` probes `active_sessions[stage_id]` and drops a dead one.
- `orchestrator/coherence.rs`: `worker_session_type` (Knowledge stage gives `SessionType::Knowledge`, else `SessionType::Stage`); `has_contract_phase` (plan_version 2 and Standard); `is_worker_session_type(stage, kind)` accepts `Contract` for a stage with a contract phase; `live_worker_sessions(work_dir, stage)` returns live sessions of the worker kind and, when none is live and the stage has a contract phase, the live `Contract` sessions; `executing_stage_incoherence(stage, assigned)` judges `stage.session` identity only; `load_assigned_session`; `block_incoherent_stage`.
- `core/coherence.rs`: `reconcile_executing_stages` every tick, `reconcile_one_stage_path` (loads the assigned session, calls `executing_stage_incoherence`, then `live_worker_sessions`, then the newest live one goes to `repair_incoherent_stage`, none goes to `escalate_incoherent_stage`). `repair_incoherent_stage(stage_id, reason, live)` calls `assign_session(live.id)` and overwrites `active_sessions[stage_id]`.
- `core/orphan_adoption.rs`: `session_is_current_for_stage(stage, session)` is true when `stage.session` names the session and it is not an Adjudication session; `register_live_current_session` inserts into `active_sessions`; `recover_orphaned_stage` settles a current session found dead after a daemon restart and charges a dead contract writer to the contract budget first (`charge_orphaned_contract_writer`, manual mode skips the charge); `route_orphaned_stage` sets `stage.session = None`; `rebuild_orphan_session` and `adopt_orphaned_agents` re-adopt a live agent with no record. `core/recovery_sessions.rs` is the caller (`recover_current_sessions`, `recover_deferred_orphans`).
- Tests at 62beb743c: see "Existing tests" below.

Read this map again at the stage base before the first edit, anchor every edit by symbol (never by line number), and report any name that moved.

## Pinned signatures

Calls (built by `contract-beside`, `core/companion.rs`):

```rust
pub(crate) fn needs_contract_writer(stage: &Stage, work_dir: &Path) -> bool;
pub(crate) fn track_contract_session(orch: &mut Orchestrator, stage_id: &str, session: Session);
pub(crate) fn retire_contract_session(orch: &mut Orchestrator, stage_id: &str) -> anyhow::Result<()>;
pub(crate) fn live_contract_session<'a>(orch: &'a Orchestrator, stage_id: &str) -> Option<&'a Session>;
// Orchestrator field, beside active_sessions
pub(super) contract_sessions: HashMap<String, Session>,
```

You add, in `orchestrator/coherence.rs`:

```rust
pub fn live_contract_writers(work_dir: &Path, stage: &Stage) -> Result<Vec<Session>>;
```

## Invariants this worker keeps

- `stage.session` is only ever a `SessionType::Stage` (Knowledge for a knowledge stage) session. `stage.unit_record.contract_session` is only ever a `Contract` session. No repair, adoption or recovery path writes a Contract session id into `stage.session`.
- Each map holds its own kind: `active_sessions[stage]` the stage session, `contract_sessions[stage]` the writer.

## Steps

1. `orchestrator/coherence.rs`: `is_worker_session_type` accepts only `worker_session_type(stage)` (drop the Contract arm). `live_worker_sessions` returns only live sessions of the worker kind (drop the Contract fallback). Add `live_contract_writers`: live `Contract` sessions of the stage when `has_contract_phase(stage)`, else empty. `executing_stage_incoherence` then judges a stage naming a Contract session as incoherent (kind mismatch), which is the wanted result.
2. `core/coherence.rs`: `reconcile_one_stage_path` unchanged in shape. `repair_incoherent_stage` receives only worker-kind sessions (step 1), so it re-links to a stage session by construction: guard with an early return that logs and leaves the stage unchanged when `live.session_type` is `Contract` (no `debug_assert!`, no panic in a daemon path). In the same pass, when `needs_contract_writer(stage, work_dir)` holds and `live_contract_writers` returns a writer that `contract_sessions` does not track, track it with `track_contract_session` and set `stage.unit_record.contract_session` inside the same `update_stage` closure that repairs the stage; a stage whose `contract_session` names a session that no longer has a live record keeps the field (the writer's exit path in stage `contract-liveness` worker `l2-routing` clears it).
3. `core/session_adoption.rs`: `adopt_live_session_if_present` adopts per kind. The newest live worker-kind session goes to `active_sessions` through the existing path. Separately, when `needs_contract_writer` holds, the newest live `Contract` session from `live_contract_writers` goes to `contract_sessions` through `track_contract_session` and `contract_session` is set in the `link_adopted_session_to_stage` closure beside `assign_session` (extend it with an optional `contract_id` parameter). A queued stage with only a live writer and no live stage session: link the writer as `contract_session`, walk the stage to Executing, leave `stage.session` unset; the next tick's start path spawns the stage session (contract-beside's `start_worktree_stage` already handles a stage with a live writer; read it at the base and confirm it does not spawn a second writer). The result is `AdoptionResult::Adopted` when either kind was adopted. `tracked_incumbent_cleared` stays for the stage slot; add `tracked_writer_cleared(stage_id) -> bool` in the same file with the same probe logic over `contract_sessions` (extract the shared probe into one private helper; do not copy it). `escalate_adoption_conflict` fires per slot: a different writer tracked than the newest live writer escalates, naming both ids.
4. `core/orphan_adoption.rs` and `core/recovery_sessions.rs`: put the new code in the new module `core/orphan_adoption/companion.rs`, declared from `orphan_adoption.rs` (keep `orphan_adoption.rs` at or under 400 lines). `register_live_current_session` registers a session whose id equals `stage.unit_record.contract_session` into `contract_sessions` through `track_contract_session`, and a session whose id equals `stage.session` into `active_sessions`; `session_is_current_for_stage` stays the gate for the stage slot and gains a sibling `session_is_current_writer(stage, session)` for the writer slot. A writer found dead after restart while the stage session is live: charge the contract budget as today (`charge_orphaned_contract_writer`), clear `stage.unit_record.contract_session`, and leave the stage Executing with its session untouched (`route_orphaned_stage` must not requeue the stage nor set `stage.session = None` for a writer). A stage session found dead while the writer is live: the existing requeue path runs; it clears `contract_session` only when the writer is also dead. An orphan with no record whose evidence says Contract is rebuilt by `adopt_orphan` and registered by the same rule. The writer found dead and the stage has no live stage session: existing behaviour (charge, requeue) holds.
5. Delete nothing else. Keep `has_contract_phase` private.

## Existing tests this stage rewrites (opened at 62beb743c; what each asserts today)

- `core/session_adoption_tests.rs` `a_live_contract_session_is_adopted_for_a_v2_standard_stage`: a queued v2 Standard stage with only a live `Contract` session; `adopt_live_session_if_present` returns `Adopted`, stage is Executing with `stage.session == contract.id` and `active_sessions["alpha"]` is the writer. Rewrite: the writer lands in `contract_sessions["alpha"]`, `stage.unit_record.contract_session == contract.id`, `stage.session` is `None`, `active_sessions` has no `alpha` entry.
- same file `a_live_stage_session_wins_over_a_live_contract_session`: both live; asserts only that `stage.session` is the worker (the writer is a fallback). Rename `both_live_sessions_are_adopted_per_kind`: `stage.session` is the worker, `stage.unit_record.contract_session` is the writer, `active_sessions["alpha"]` the worker, `contract_sessions["alpha"]` the writer. Rejects an adoption that drops the writer or puts it in the stage slot.
- same file `a_contract_session_is_never_adopted_without_a_contract_phase` (v1 Standard and v2 Knowledge with a live `Contract` session; expects `Absent` and the stage stays Queued): unchanged and must pass.
- same file `malformed_only_session_inventory_prevents_replacement_spawn`, `start_stage_leaves_a_stage_whose_file_is_not_startable_alone`, `start_stage_adopts_a_live_worker_once_a_waiting_stage_is_queued`: unchanged and must pass.
- `core/coherence_tests.rs` `an_executing_v2_stage_on_its_contract_session_is_left_alone`: Executing v2 stage with `stage.session` naming a live `Contract` session; reconcile leaves it Executing with the same session. This is the serial order this plan removes. Rewrite `an_executing_stage_naming_its_writer_as_its_session_is_repaired_to_the_stage_session`: with a live stage session also present the stage is re-linked to the stage session and the writer id is never in `stage.session`; with no live stage session the stage is escalated Blocked (incoherent), and `contract_sessions` still tracks the writer.
- same file `an_executing_stage_pointing_at_an_adjudicator_is_relinked_to_its_live_worker` (Adjudication named, one live Stage session, re-linked to the stage session and tracked): unchanged and must pass. `an_executing_stage_with_no_live_worker_is_blocked`, `uncertain_worker_inventory_keeps_the_executing_assignment`, `a_coherent_executing_stage_is_left_alone`: unchanged and must pass.
- `orchestrator/coherence.rs` `mod tests`: `executing_v2_standard_stage_naming_its_contract_session_is_coherent` (a Contract session named by `stage.session` of a v2 Standard stage yields no incoherence) now yields an incoherence naming kind `Contract`; rewrite and rename `executing_v2_standard_stage_naming_its_contract_session_is_incoherent`. `a_contract_session_is_incoherent_without_a_contract_phase` stays and must pass.
- `tests_session_registry_adoption.rs` `a_recordless_contract_agent_is_found_by_its_tracking_key` and `a_stage_session_aliasing_another_stages_contract_keeps_its_owner` assert only `orphan_evidence` output (id, stage, `session_type`, tracking key). They do not read a stage slot and do not change; they must pass. Add one test there: `a_recordless_contract_agent_is_registered_in_the_writer_slot` (the `Orchestrator`-level adoption registers the rebuilt writer into `contract_sessions`, not `active_sessions`).

## Tests

Put the new ones in `core/companion_adoption_tests.rs` (helpers copied from the sibling test files' `orchestrator_for`, `queued_stage`, `live_session` patterns; import them with `use super::...` or duplicate the few lines, whichever the sibling files do).

- `restart_adopts_both_sessions_each_into_its_slot`: stage Executing with `session` and `contract_session` naming two live records, fresh `Orchestrator`; run the recovery pass (`recover_current_sessions`). `active_sessions` holds the stage session, `contract_sessions` the writer, no spawn recorded by the fake backend. Rejects adopting one kind only or putting the writer in the stage slot.
- `a_dead_writer_after_restart_leaves_the_live_stage_session_untouched`: writer record dead, stage session live; after recovery the stage is Executing, `stage.session` unchanged, `contract_session` cleared, contract budget attempts raised by one. Rejects a requeue of the stage on a writer's death.
- `a_dead_stage_session_after_restart_keeps_the_live_writer_tracked`: the opposite; the stage requeues via the existing path and `contract_sessions` still holds the writer. Rejects dropping a live writer when the stage session dies.
- `repair_never_links_stage_session_to_the_writer`: Executing v2 Standard stage whose `stage.session` names a dead `Stage` session; the only live worker is a writer (the newest live session). After `reconcile_executing_stages`, `stage.session` is not the writer id (the stage is escalated), `contract_session` is the writer. Rejects the relink to the newest live worker of any kind.
- `second_live_writer_escalates_adoption`: `contract_sessions` tracks writer A, writer B is live on disk: the stage is Blocked naming both. Rejects silently picking one.
No fixture in these tests reads a project; they build stages in code.

## Checks to run

```bash
cd loom && cargo check --lib --tests
cd loom && cargo test --lib orchestrator::core::session_adoption
cd loom && cargo test --lib orchestrator::core::coherence
cd loom && cargo test --lib orchestrator::coherence
cd loom && cargo test --lib companion_adoption_tests
cd loom && cargo test --lib orchestrator::tests_session_registry_adoption
cd loom && cargo fmt -- --check
```

## Traps

- Two sessions share one worktree and one stage id: every map keyed by stage id assumes one session. Source: `doc/plans/briefs/compiled-plans/common.md` K3.
- `live_worker_sessions` returned the Contract fallback at 62beb743c, so the repair relinked to whatever was newest; with a writer beside, the newest live worker is the writer.
- `has_contract_phase` is true for any v2 Standard stage, with or without contracts; the companion test is `needs_contract_writer` (contracts declared and no freeze record). A frozen stage must not adopt a stray live Contract session into the writer slot: a live `Contract` session on a frozen stage is left alone and logged.
- Do not edit `core/companion.rs`, `orchestrator.rs` or `session_lifecycle.rs`; they belong to the finished stage. A needed change there is reported.
- Production files stay at or under 400 lines and functions at or under 50: `orphan_adoption.rs` sat at 366 lines at 62beb743c.
- Plan 1 names (`TreeWriters`) are not yours; worker `l4-quiet-phases` owns them.

## Report back

Files changed; every name that moved from the code map; any file outside your list you needed (`core/companion.rs`, `orchestrator.rs`); anything for plan 5 (the Contract fallback of `live_worker_sessions` is deleted); anything unresolved.
