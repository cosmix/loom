Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w5-tick-place

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Wave 2: starts when w1-decide-lifecycle, w2-decide-checks and w3-attempt-files have returned, in one message with w4-tick-stage and w6-executor-request-quiet.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) do not exist at 62beb743c: read them at the stage base. Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP1 (the fill), DP2 (the tick's entry and order), AD4's caller side, DP8 (worker waits and shifts) and DP11 (the keys read on every tick), and the live ports. After every stage's pass (worker w4), one placement runs over the ready entries of every stage at once: a Claude admission writes its claim token, a native admission calls `admit_unit`, and the admission state is updated from the tick's signals and returned workers.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch.rs` (the skeleton wrote the types and a no-op `tick_units`)
- `loom/src/orchestrator/core/unit_dispatch/ports.rs` (the trait is pinned; you fill `LivePorts`)
- `loom/src/orchestrator/core/unit_dispatch/place_pass.rs`, `loom/src/orchestrator/core/unit_dispatch/place_pass_tests.rs`
- `loom/src/orchestrator/core/unit_dispatch/fill.rs`, `loom/src/orchestrator/core/unit_dispatch/fill_tests.rs`

## Read first (read-only)

- `skeleton-surface.md` sections 1 to 3, and the skeleton surfaces of stages `admission` (its closing list "What stage dispatch must do with this surface" binds you), `claude-units` (`token::write`, `prompt_head`, `claimed`, the bind report), `native-lane` (`admit_unit`, `UnitStart`, `read_worktree_brief`), `throttle-signals` (`claude_rows`, `proven_path`) and `native-subagents` (`NativeUnitState.children`, `NativeChild.live`), all in `doc/plans/briefs/native-units-and-admission/`.
- `loom/src/orchestrator/core/run.rs::run_tick`: the tick order; `tick_units` runs after `tick_native_workers` and before `start_ready_stages`, so the stages key read here bounds this tick's stage starts.
- `loom/src/orchestrator/core/native_workers.rs`: the shape of a tick method on `Orchestrator`.
- `loom/src/orchestrator/core/orchestrator.rs`: `active_sessions: HashMap<String, Session>` (stage id to its tracked session), `config.work_dir`, `config.repo_root`, `config.plan_id`.
- `loom/src/user_config/keys.rs::spec(name)` and `loom/src/user_config/scoped.rs::load_strict(base, spec) -> Result<ConfigValue>` (project tier, then user tier, then the key's default; `ConfigValue::Number(u32)`). `base` is the repository root.
- `loom/src/fs/stage_store/persistence.rs::load_stage(stage_id, work_dir)`, `loom/src/fs/stage_admission.rs::lock_for_daemon`.
- `loom/src/orchestrator/busy.rs::while_busy` and `BusyOp::{CodexLaneProbe, AgyLaneProbe}`, as `stage_executor.rs::refresh_codex_lane_note` uses them around `codex_backend::codex_lane()` and `agy::lane::agy_lane()` (the first call runs the sandbox probe).
- `loom/src/subagent_lifecycle/claude_running.rs`: `started_workers(work_dir, stage_id, session_id)`, `StartedWorker`, `proven_path`.
- `loom/src/verify/contracts/changes.rs::{stage_base, changed_paths}` and `git::worktree::WorktreeGit::pinned(repo_root, worktree)`.
- Plan 2 at the stage base: `host_verify::test_jobs::{submit, load_result}`, `test_jobs::read_log_tail(work_dir, stage_id, job_id, max_bytes)`, and `verify::review::coverage::due_files(&rounds, &current, &exempt)` with `verify::review::store::load_rounds`, `verify::review::fingerprint::compute` and `coverage::Exempt::for_stage`. Plan 3 at the stage base: `crate::unit_claims::load(work_dir, stage_id) -> Result<Option<UnitClaims>>` and `UnitClaims::is_held(unit_id)`; a unit absent from the record is not held.

## The change

### ports.rs: LivePorts

Each method is one call of what its doc comment names; none decides anything. Specific points:

- `held_units`: the ids of `stage.units` for which `unit_claims::load(..)?` holds and `is_held(id)` is true; no record holds nothing. It needs the stage's unit ids: load the stage with `load_stage`.
- `claude_worker`: the `started_workers` row whose `agent_id` matches, its transcript proven with `claude_running::proven_path`; None otherwise.
- `native_unit`: `native_worker::index::invocation_state`, and `native_worker::store::read_cancel(&invocation_dir(..))` (an error reading the cancel request is no cancel request).
- `report_tail`: `Native { invocation_id }`: `attempt::native_report_tail`; `Claude { agent_id }`: `claude_worker` then `attempt::claude_report_tail`; otherwise None.
- `submit_test`, `test_log_tail`, `due_files`: the three seams of plan 2 in `skeleton-surface.md` ("Seams for plan 2"). Bind each to the names that section gives, with the behaviour it states: `submit_test` maps `RefusalKind::Capacity` and `RefusalKind::NotLive` to `Full` and `RefusalKind::Permanent` to `Refused`, by the kind and never by matching text. If a name differs at the stage base, stop and report.
- `family_record`: `ports.native_unit` state of the unit, then `crate::native_worker::index::family_record(work_dir, &state, changed)` (inert in this worktree: None).
- `changed_paths`: `WorktreeGit::pinned(repo_root, worktree)`, `stage_base(&repo, work_dir)`, `changed_paths(&repo, worktree, &base)`; the repository root from `WorkDir::new(work_dir)?.repo_root()`.
- `lanes_available`: `(codex_lane() == CodexLane::Native, agy_lane() == AgyLane::Native)`, each inside `busy::while_busy` as `refresh_codex_lane_note` does.
- `provider_view`, `place`, `fresh_admission`, `apply_ceilings`, `apply_tick`: the functions of stage admission, with `reading_of(snapshot, provider)` and `PlaceInput::from_entry(entry, licensed)`.

### unit_dispatch.rs: tick_units

`tick_units(&mut self)`, each step in a private function under 50 lines:

1. `let now = Utc::now()`. Read the five keys again (DP11): `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` (0 is no ceiling: `Ceilings` holds None), `ceilings.stages_at_once` (at least 1) and `ceilings.shift_percent` (as `f64`), each through `load_strict(&self.config.repo_root, keys::spec(name)?)`. A key that fails to read keeps the value of the last tick, with one warning per key and error text under `self.units.warned`. `loom run -p` overrides the stages key where it is used (worker w6), never here.
2. The stages: each entry of `self.active_sessions` whose stage file (`load_stage`) is `Executing`, of type `Standard`, names that session (`stage.session.as_deref() == Some(&session.id)`), and has a queue file (`units::queue::load(..)` is `Ok(Some(_))`). Errors: skip that stage with one warning.
3. `stage_pass(&LivePorts, &mut self.units, work_dir, repo_root, &stage, &session_id, now)` for each; an error is logged at `warn!` with the stage and the tick goes on: one stage never stops another.
4. `place_pass(&LivePorts, &mut self.units, work_dir, repo_root, plan_id, &stages, &reports, now)`, with `plan_id = self.config.plan_id.as_deref().unwrap_or_default()`; an error is logged.

### place_pass.rs

`place_pass(ports, state, work_dir, repo_root, plan_id, stages, reports, now)`:

1. Admission state: `units::admission::load(work_dir)?`, or `ports.fresh_admission(&state.limits.ceilings)` when absent; then `ports.apply_ceilings(&adm, &state.limits.ceilings)` before any placement (a lowered ceiling applies on the tick it is read).
2. Counts (AD2), over every stage of `units::queue::stages(work_dir)`, not only the executing ones: one per entry whose `holds_slot()` is true, to `entry.lane.provider()`; plus, for each native entry in `Started`, the children of its `NativeUnitState` (`ports.native_unit`) whose `live` is true. An unreadable queue counts nothing and is warned once.
3. Restore tokens (a restart between a queue write and a token write, or a token lost): for each executing stage, each Claude entry in `Admitted` with neither an admitted nor a claimed token of its id (`token::admitted`, `token::claimed`): write it again (step 6's token).
4. Candidates: for each executing stage, `decide::ready::ready_waiting(&queue)`; each candidate is (stage, entry id, `ready_since`). Order: those with a `ready_since` first, oldest first, then the rest; ties by stage id, then queue order. With no candidate, skip to step 8 without probing lanes.
5. The view: `snapshot = ports.quota(work_dir)`, `(codex, agy) = ports.lanes_available()` (Claude is always available), and for each provider `ports.provider_view(&snapshot, p, now.timestamp(), state.limits.shift_percent, available, count, adm.of(p))`.
6. Decide, in candidate order, with no write yet: `placement = ports.place(entry, &stage.implementers, &view)`. On `Admit { lane, .. }` add one to `view.of_mut(lane.provider()).count` before the next candidate (without it a bound admits a whole tick's entries past it). On `Wait(Some(reason))` mark `waiting_for_room` for the entry's own provider and keep the reason in `state.wait_reasons`; on `Wait(None)` (no lane can start it now) warn once per (stage, unit). Nothing else holds a candidate back: with no ceiling and no signal, twelve ready entries are twelve admissions on this tick.
7. Apply, per stage, under `lock_for_daemon` (a busy lock: skip the stage this tick; its candidates' counts stay raised for this tick only) and in one `queue::update`. Reload the stage with `load_stage` under the lock and skip it unless it is `Executing`. For each decision of that stage, find the entry by id and skip it unless it is still `Waiting`:
   - `Admit { lane, shift }`: when `lane != entry.lane` and the entry is an implement entry, `decide::fill::set_lane(entry, lane)` (review, fix and lead entries keep their agent). When `shift` is `Some(reason)`: `waits::note_shift(work_dir, plan_id, own_provider, reason)`. When `ready_since` is `Some(t)`: `waits::note_worker_wait(work_dir, plan_id, lane.provider(), reason, (now - t).num_seconds().max(0) as u64)`, where `reason` is `state.wait_reasons`'s entry, else `Ceiling` when the view shows a ceiling on that provider, else `WorkingLimit`; then clear `ready_since` and the map entry. A Claude lane: unless `token::claimed` already holds a token of this id and attempt (a restart after the session claimed it), `token::write(work_dir, stage_id, &ClaimToken { unit_id, attempt, kind, agent_type, model, effort, prompt_head: token::prompt_head(stage_id, unit_id, attempt, &entry.brief), scope, admitted_at: now })`; then `state = Admitted`. The token is written inside the closure, before the queue is saved: a crash between them leaves a token for a waiting entry, which the next tick's admission writes again with the same content. A native lane: `(brief, shown) = attempt::start_brief(work_dir, &worktree, entry)?`; `NativeStart { unit_id, provider: lane.provider(), model, effort, brief, shown_brief_path: shown, owner_session_id: session_id }`; `ports.admit_unit(work_dir, &stage, &start)` (the live port builds `native_worker::admission::UnitStart` from it, with `provider: lane::native_provider(start.provider)?`, and calls `native_worker::admission::admit_unit`): `Admitted` or `AlreadyAdmitted` (a restart after an admission whose queue write was lost) set `state = Started`, `worker = Native { invocation_id }`, `started_at = Some(now)`; `Err(text)` leaves the entry `Waiting` with one warning per (unit, text) (for example an invocation that still holds its processes; the next tick tries again).
   - `Wait(Some(_))`: `ready_since.get_or_insert(now)`.
8. Facts: `TickFacts { now, ceilings, throttles: every report's signals, claude/codex/agy: ProviderTick { count: view count after placement, ended_starts: the reports' ended starts of that provider, waiting_for_room } }`; `adm = ports.apply_tick(&adm, &facts)`; `units::admission::save(work_dir, &adm)`. Every signal is passed; `apply_tick` drops the ones it applied before.

### fill.rs

`fill_queue(work_dir, stage)` (DP1): `Ok(false)` when `stage.units` is empty (a stage without units runs as at the stage base) or `units::queue::load(..)?` is Some (a relaunch for a handoff, a crash or a deferred launch keeps the queue: it is the same stage attempt; reset and retry drop it). Otherwise `queue::update(work_dir, &stage.id, |q| { q.units = decide::fill::fill_entries(&stage.units); Ok(true) })`. Worker w6 calls it in `stage_executor.rs` after the pre-spawn gates (plan 3's claim check runs there) and before the first agent is launched, under the stage admission lock `start_stage` holds.

## Tests to write

`place_pass_tests.rs`, on `FakePorts` with temp work directories and stages built as in `stage_executor_tests.rs`:

- `twelve_independent_units_start_on_the_first_tick`: twelve haiku entries, no ceiling, no signal: twelve tokens in `admitted/`, every entry `Admitted`. Rejects any cap or batch. The contract of the same name is the stage's.
- `with_six_codex_workers_set_the_seventh_waits_and_its_wait_is_recorded`: ceilings with `codex: Some(6)`, seven terra entries: six `admit_unit` calls, the seventh `Waiting` with `ready_since` set; after one entry ends and a later tick admits it, `waits.json` holds one Codex wait behind a ceiling. Rejects a tick that does not raise the view's count after each admission.
- `a_shift_is_counted_with_its_reason`: `forced` answers `Admit { lane: CodexTerra, shift: Some(LeadingSignal) }` for a haiku entry: the entry starts on Codex terra and `waits.json` counts one shift away from Claude.
- `a_refused_native_admission_keeps_the_entry_waiting`.
- `an_admitted_entry_whose_token_is_gone_gets_it_again` and `a_claimed_token_is_not_written_twice`.
- `a_held_entry_is_not_placed`.
- `the_tick_passes_signals_and_returned_starts_to_admission`: the recorded `TickFacts` hold the report's signals and starts and the count after placement.
- `counts_cover_every_stage_and_live_children`: an admitted entry of another stage and a started native entry with two live children of three.

`fill_tests.rs`:

- `the_queue_exists_before_the_first_spawn`: a stage with units: `fill_queue` is true and the queue holds one waiting entry per unit.
- `a_second_fill_changes_nothing`: after an entry was moved to `Started`, `fill_queue` is false and the queue is unchanged.
- `a_stage_without_units_gets_no_queue`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::place_pass
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::fill
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch.rs loom/src/orchestrator/core/unit_dispatch/ports.rs loom/src/orchestrator/core/unit_dispatch/place_pass.rs loom/src/orchestrator/core/unit_dispatch/fill.rs loom/src/orchestrator/core/unit_dispatch/place_pass_tests.rs loom/src/orchestrator/core/unit_dispatch/fill_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch.rs loom/src/orchestrator/core/unit_dispatch/ports.rs loom/src/orchestrator/core/unit_dispatch/place_pass.rs loom/src/orchestrator/core/unit_dispatch/fill.rs
```

## Traps

- Lock order: stage admission lock, then the queue's own lock (inside `queue::update`), never the reverse. The inbox drain calls `request_unit` in the same order on the same thread.
- `admit_unit` is called only under the stage admission lock with the stage reloaded as `Executing` under it (its contract).
- The queue file is the state across a restart. `UnitTickState` may hold only what a tick can read again; the wait reasons are the one loss, and step 7 says what a lost reason becomes.
- `place`, `provider_view` and the admission transitions are stubs in this worktree: reach them only through `ports`.
- No production file outside `commands` and `cli` imports `crate::commands`.
- Nothing you write caps, delays or batches admissions; the only reasons an entry waits are the ones `place` returns.

## Report

Files changed with line counts; the commands and their results; plan 2's and plan 3's names as you bound them; lines added and deleted outside tests; any seam you could not bind, with what you need.
