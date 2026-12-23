Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w5-tick-place

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Wave 2: starts when w1-decide-lifecycle, w2-decide-checks and w3-attempt-files have returned, in one message with w4-tick-stage, w6-executor-request-quiet, w8-check-jobs and w9-live-ports.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP2 (the tick's entry and order), AD1 and AD4's caller side, DP8 (worker waits and shifts) and DP11 (the keys read on every tick). After every stage's pass (worker w4), the admission state takes the tick's signals and ends, and then one placement runs over the ready entries of every stage at once: a Claude admission writes its claim token, a native admission calls `admit_unit`.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch.rs` (the skeleton wrote the types and a no-op `tick_units`; the main agent added the module lines)
- `loom/src/orchestrator/core/unit_dispatch/place_pass.rs`, `loom/src/orchestrator/core/unit_dispatch/place_pass_tests.rs`

## Read first (read-only)

- `skeleton-surface.md` sections 1 to 3, and the skeleton surfaces of stages `admission` (`TickFacts`, `ProviderTick`; its closing list "What stage dispatch must do with this surface" binds you), `claude-units` (`token::write`, `prompt_head`, `admitted`, `claimed`) and `native-subagents` (`NativeUnitState.children`, `NativeChild.live`), all in `doc/plans/briefs/native-units-and-admission/`.
- `loom/src/orchestrator/core/run.rs::run_tick`: the tick order; `tick_units` runs after `tick_native_workers` and before `start_ready_stages`, so the stages key read here bounds this tick's stage starts.
- `loom/src/orchestrator/core/native_workers.rs`: the shape of a tick method on `Orchestrator`.
- `loom/src/orchestrator/core/orchestrator.rs`: `active_sessions: HashMap<String, Session>` (stage id to its tracked session), `config.work_dir`, `config.repo_root`, `config.plan_id`.
- `loom/src/user_config/keys.rs::spec(name)` and `loom/src/user_config/scoped.rs::load_strict(base, spec) -> Result<ConfigValue>` (project tier, then user tier, then the key's default; `ConfigValue::Number(u32)`). `base` is the repository root.
- `loom/src/fs/stage_store/persistence.rs::load_stage(stage_id, work_dir)`, `loom/src/fs/stage_admission.rs::lock_for_daemon`.
- `units::queue::{StartRefusal, REFUSED_GRACE_SECS}` (`shared-types.md`): why a waiting entry could not be started; the queue watch reads it.
- Worker w9 fills `LivePorts` in `live_ports.rs`; you name the type and call nothing in it from a test.

## The change

### unit_dispatch.rs: tick_units

`pub(super) fn tick_with(&mut self, ports: &dyn ports::UnitPorts)` holds the body, each step in a private function under 50 lines; `tick_units` is the one call `self.tick_with(&LivePorts)`. The live tick tests of stage `doctrine` drive `tick_with`.

1. `let now = Utc::now()`. Read the five keys again (DP11): `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` (0 is no ceiling: `Ceilings` holds None), `ceilings.max_parallel` (into `TickLimits.stages_at_once`; at least 1) and `ceilings.shift_percent` (as `f64`), each through `load_strict(&self.config.repo_root, keys::spec(name)?)`. A key that fails to read keeps the value of the last tick, with one warning per key and error text under `self.units.warned`. `loom run -p` overrides the stages key where it is used (worker w6), never here.
2. The stages: each entry of `self.active_sessions` whose stage file (`load_stage`) is `Executing`, of type `Standard`, names that session (`stage.session.as_deref() == Some(&session.id)`), and has a queue file (`units::queue::load(..)` is `Ok(Some(_))`). Errors: skip that stage with one warning.
3. `stage_pass(ports, &mut self.units, work_dir, repo_root, &stage, &session_id, now)` for each; an error is logged at `warn!` with the stage and the tick goes on: one stage never stops another.
4. `place_pass(ports, &mut self.units, work_dir, repo_root, plan_id, &stages, &reports, now)`, with the stages whose pass returned Ok and whose report does not say `holds_unread` (a stage whose pass failed has an unsettled queue, and nothing is placed from it on this tick; its entries still count in step 2 below) and every report returned, with `plan_id = self.config.plan_id.as_deref().unwrap_or_default()`; an error is logged.

### place_pass.rs

`place_pass(ports, state, work_dir, repo_root, plan_id, stages, reports, now)`. The admission state is brought up to date before anything is placed: a unit a throttle ended on this tick waits again already, and placing it before the cut would send it back into the overload; and a slot a clean end freed must be counted before a waiter takes it.

1. Admission state: `units::admission::load(work_dir)`; absent, or an error (one warning), is `ports.fresh_admission(&state.limits.ceilings)`; then `ports.apply_ceilings(&adm, &state.limits.ceilings)` (a lowered ceiling applies on the tick it is read).
2. Counts (AD2), over every stage of `units::queue::stages(work_dir)`. A stage that is `Executing`, `WaitingForInput` or `NeedsHandoff` counts one per entry whose `holds_slot()` is true, to `entry.lane.provider()`. Any other stage (blocked, parked, skipped, completed, or a stage file that cannot be read) has nobody who settles its entries, so only its native entries in `Started` count whose `NativeUnitState` is not terminal, or still holds its processes: a Claude worker of such a stage went with its session, and an entry left `Started` there would hold a slot until a reset. To both add, for each counted native entry in `Started`, the children of its `NativeUnitState` (`ports.native_unit`) whose `live` is true. An unreadable queue counts nothing and is warned once.
3. Facts, then the admission state: `TickFacts { now, ceilings, throttles: every report's signals, claude/codex/agy: ProviderTick { count, ended_starts, waiting_for_room } }`. `count` is the provider's count of step 2 plus its entries in the reports' `ended`: the count a signal was seen at. `ended_starts` are those entries' starts. `waiting_for_room` is true when `state.wait_reasons`, as the previous tick left it, names an entry that is still `Waiting` on that provider's lane; after a restart the map is empty, which delays one rise by a tick. `adm = ports.apply_tick(&adm, &facts)`. Every signal is passed; `apply_tick` drops the ones it applied before. Take the map out of the state (`previous = std::mem::take(&mut state.wait_reasons)`): the steps below write the new one.
4. Finish starts the queue records and nothing carried out (a crash after step 8's save, a token that could not be written, a token lost), for each listed stage under the lock and the reload of step 8. Native: each native entry in `Admitted` (it has no worker, and `started_at` is the time its start was decided): `ports.native_since(work_dir, stage_id, &entry.id, started_at)`; Some, running or long ended, is the entry's worker (`Started`, `Worker::Native`, `started_at` kept), so the next pass settles it like any other; None goes through step 8's native start with the entry as it stands. Without the look-up an invocation that ran and released while the daemon was down would be started a second time. Claude: each Claude entry in `Admitted` with neither an admitted nor a claimed token of its id and attempt: write it again (step 8's token). Read `token::admitted` first and `token::claimed` second: a session that claims between the two reads moves the token from the first list to the second, and the other order would miss it and offer the unit twice.
5. Candidates: for each executing stage, `decide::ready::ready_waiting(&queue)`. An entry with `decide::ready::retry_not_before(entry)` later than `now` is no candidate yet (AD1's retry hold): its wait reason is `WaitReason::WorkingLimit` in `state.wait_reasons`, and it waits like an entry with no room. Each candidate is (stage, entry id, `ready_since`). Order: those with a `ready_since` first, oldest first, then the rest; ties by stage id, then queue order. With no candidate, skip steps 6 and 7, so that no lane is probed; step 8 still sets `ready_since` on the entries under the retry hold.
6. The view: `snapshot = ports.quota(work_dir)`, `(codex, agy) = ports.lanes_available()` (Claude is always available), and for each provider `ports.provider_view(&snapshot, p, now.timestamp(), state.limits.shift_percent, available, count, adm.of(p))` with the count of step 2.
7. Decide, in candidate order, with no write yet: `placement = ports.place(entry, &stage.implementers, &view)`. On `Admit { lane, .. }` add one to `view.of_mut(lane.provider()).count` before the next candidate (without it a bound admits a whole tick's entries past it). On `Wait(Some(reason))` keep the reason in `state.wait_reasons`; on `Wait(None)` (no lane can start it now) warn once per (stage, unit). Nothing else holds a candidate back: with no ceiling and no signal, twelve ready entries are twelve admissions on this tick.
8. Apply, per stage, under `lock_for_daemon` (a busy lock: skip the stage this tick; its candidates' counts stay raised for this tick only) and in one `queue::update`. Reload the stage with `load_stage` under the lock and skip it unless it is `Executing` and still names the session of `stages`. A stage with nothing to change (only waits whose `ready_since` is set) is not written. For each decision of that stage, find the entry by id and skip it unless it is still `Waiting`. **The queue is saved before anything is published.** This closure starts nothing: it records the decision, and the token or the worker follows after the save, still under the admission lock. A crash or a failed save then leaves either an entry that still waits and has neither, or an `Admitted` entry that step 4 finishes on the next tick; a token or a worker the queue knows nothing of cannot exist, and an entry whose worker runs is never placed again, on this lane or another.
   - `Admit { lane, shift }`: work on a copy of the entry. When `lane != entry.lane` and it is an implement entry, `decide::fill::set_lane(&mut copy, lane)` (review, fix and lead entries keep their agent). Set `refused = None` and `state = Admitted`, for a native lane also `started_at = Some(now)`; `ready_since` stays until the start succeeded. Put the copy in the entry's place. After the `update` returned Ok, start each recorded entry (a private function per kind); the results go into one second `queue::update` of the stage:
     - A Claude lane: `token::write(work_dir, stage_id, &ClaimToken { unit_id, attempt, kind, agent_type, model, effort, prompt_head: token::prompt_head(stage_id, unit_id, attempt, &entry.brief), scope, admitted_at: now })`. A write error is a warning: the entry stays `Admitted` and step 4 writes the token on the next tick.
     - A native lane: `attempt::start_brief(work_dir, &worktree, &copy)`, then `ports.admit_unit(work_dir, &stage, &NativeStart { unit_id, provider: lane.provider(), model, effort, brief, shown_brief_path: shown, owner_session_id: session_id })`. `Admitted` or `AlreadyAdmitted` set `state = Started`, `worker = Native { invocation_id }`. An unreadable brief or `Err(text)` (for example an invocation that still holds its processes, or a stage with an unverified native record) puts the entry back to `Waiting` on the lane it had before this step, `started_at` None, and sets `refused = Some(StartRefusal { since: <the since of the refusal that stood before this step, else now>, text })`: the next tick tries again, and after `REFUSED_GRACE_SECS` the queue watch shows the text to the stage session, which may take the unit over with a fix request. One warning per (unit, text) as well.
     - Only when the start succeeded: when `shift` is `Some(reason)`: `waits::note_shift(work_dir, plan_id, own_provider, reason)`; when `ready_since` is `Some(t)`: `waits::note_worker_wait(work_dir, plan_id, lane.provider(), reason, (now - t).num_seconds().max(0) as u64)`, where `reason` is the entry's in `previous`, else `Ceiling` when the view shows a ceiling on that provider, else `WorkingLimit`; and clear `ready_since` in the second update. A crash before these lines loses one figure and never counts one twice. An error writing the waits file is a warning.
   - `Wait(Some(_))`, and an entry under the retry hold: `ready_since.get_or_insert(now)`.
9. `units::admission::save(work_dir, &adm)` when it differs from what step 1 loaded.

## Tests to write

`place_pass_tests.rs`, on `FakePorts` with temp work directories and stages built as in `stage_executor_tests.rs`:

- `twelve_independent_units_start_on_the_first_tick`: twelve haiku entries, no ceiling, no signal: twelve tokens in `admitted/`, every entry `Admitted`. Rejects any cap or batch. The contract of the same name is the stage's.
- `with_six_codex_workers_set_the_seventh_waits_and_its_wait_is_recorded`: ceilings with `codex: Some(6)`, seven terra entries: six `admit_unit` calls, the seventh `Waiting` with `ready_since` set; after one entry ends and a later tick admits it, `waits.json` holds one Codex wait behind a ceiling. Rejects a tick that does not raise the view's count after each admission.
- `a_shift_is_counted_with_its_reason`: `forced` answers `Admit { lane: CodexTerra, shift: Some(LeadingSignal) }` for a haiku entry: the entry starts on Codex terra and `waits.json` counts one shift away from Claude.
- `a_refused_native_admission_is_kept_on_the_entry`: `refusal` set: the entry is `Waiting` on its own lane with `refused` holding the text; a second tick keeps `since` and takes the newer text; with a forced shift nothing is counted while it is refused; with the refusal gone it is `Started` and `refused` is None.
- `one_unreadable_brief_does_not_stop_the_others`: three native entries, the second one's plan brief missing from the worktree: the first and the third are `Started` in the saved queue, the second is `Waiting` with `refused`. Rejects a step that gives up the others for one entry's error.
- `a_start_cut_short_is_finished_once`: a native entry `Admitted` with `started_at` t. With `FakePorts.started` holding an invocation of the unit created after t whose state is ended and released: the entry is `Started` with that invocation and `admit_unit` was not called; with one created before t, or none: `admit_unit` is called once. A changed quota answer between the two ticks starts it on no other lane. Rejects a restart that runs an attempt twice.
- `the_queue_is_saved_before_a_start`: wrap `FakePorts` so that `admit_unit` reads the queue file: it holds the entry `Admitted` on the chosen lane. Rejects a worker the queue does not know.
- `a_stage_whose_holds_are_unread_places_nothing`, driven through the function that picks the stages for `place_pass`.
- `an_admitted_entry_whose_token_is_gone_gets_it_again` and `a_claimed_token_is_not_written_twice`; `a_claimed_token_of_an_earlier_attempt_is_no_claim`: an entry `Admitted` at attempt 2 with only attempt 1's token in `claimed/`: the token of attempt 2 is written.
- `a_held_entry_is_not_placed`.
- `a_throttled_retry_waits_its_hold`: an entry whose newest attempt ended `Throttled` 30 seconds ago with `same_rung_requeues` 1: not admitted, `ready_since` set, its wait reason `WorkingLimit`; at 61 seconds admitted. A second entry beside it, on its first attempt, is admitted on the first tick. The same entry alone in the queue: `ready_since` is set on the first tick.
- `the_admission_state_is_updated_before_placement`: a report with one Codex signal and one ended Codex start, one Codex entry still `Started` and one waiting: the recorded `TickFacts` hold the signal, the start and a count of 2, and they were recorded before the first `place` call (the fake keeps the order of its calls). Rejects a tick that places into an overload it has already read.
- `an_unreadable_admission_file_starts_fresh`: an `admission.json` that does not parse: the pass places its entries and writes a valid file.
- `counts_cover_live_stages_and_live_children`: an admitted entry of another executing stage and a started native entry with two live children of three count; a blocked stage's started Claude entry does not, and its running native entry does.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::place_pass
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch.rs loom/src/orchestrator/core/unit_dispatch/place_pass.rs loom/src/orchestrator/core/unit_dispatch/place_pass_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch.rs loom/src/orchestrator/core/unit_dispatch/place_pass.rs
```

## Traps

- Lock order: stage admission lock, then the queue's own lock (inside `queue::update`), never the reverse. The inbox drain calls `request_unit` in the same order on the same thread.
- `admit_unit` is called only under the stage admission lock with the stage reloaded as `Executing` under it (its contract).
- The queue file is the state across a restart. `UnitTickState` may hold only what a tick can read again; the wait reasons are the one loss, and steps 3 and 8 say what a lost reason becomes.
- Publish after the save, never before: a token or an invocation is visible to other processes the moment it exists.
- `place`, `provider_view` and the admission transitions are stubs in this worktree: reach them only through `ports`.
- No production file outside `commands` and `cli` imports `crate::commands`.
- Nothing you write caps, delays or batches admissions; the only reasons an entry waits are the ones `place` returns and the retry hold after a throttle.

## Report

Files changed with line counts; the commands and their results; lines added and deleted outside tests; any seam you could not bind, with what you need.
