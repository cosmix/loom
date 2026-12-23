Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w6-executor-request-quiet

Lane: codex sol, effort high; common.md rule 13 binds you, about 30 minutes. Wave 2: starts when w1-decide-lifecycle and w3-attempt-files have returned, in one message with w4-tick-stage, w5-tick-place, w8-check-jobs and w9-live-ports.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP8 (the stage wait), DP10, DP11 (where the stages bound is used), DP12 and the scheduling report's three new lists (working limits, unbound entries, native subagent states): the stages-at-once bound read from the key unless `loom run -p` was given, the wait of a stage that bound held back, the fill call before the first launch, the fix request, and the gate's predicate counting queued units as writers. The hold of a silent stage session is worker w7's.

## Files you own

- `loom/src/orchestrator/core/stage_executor.rs` (364 lines after plans 1 to 3, 367 after the skeleton: your edits add at most 20 lines there, and every decision with more than one statement lives in `stages.rs`, the list of native providers and the marking of a capped stage included)
- `loom/src/orchestrator/core/unit_dispatch/stages.rs`, `loom/src/orchestrator/core/unit_dispatch/stages_tests.rs`
- `loom/src/units/request.rs`, `loom/src/units/request_tests.rs`
- `loom/src/host_verify/submit_quiet_writers.rs` (`TreeWriters`, `writing`, `tree_writers`: the DP10 edit is here), its parent `loom/src/host_verify/submit_quiet.rs` (plan 1's file, which re-exports them) and the test file `loom/src/host_verify/submit_quiet_tests.rs` (the tests below)
- `loom/src/commands/verify_timing.rs` and `loom/src/commands/verify_timing_tests.rs` (plan 1's refusal and its tests: the queued ids in the refusal text, and every literal of `TreeWriters`)
- `loom/src/orchestrator/core/gate_autorun_tests.rs` (plan 1's tests of the gate tick, only where a literal of `TreeWriters` needs the new field; if the file has another name at the stage base, the one `rg` finds is yours, and you report the name)

## Read first (read-only)

- `skeleton-surface.md` sections 1 (`stages.rs` signatures, `UnitTickState.capped_stages` and `native_providers`, `OrchestratorConfig.max_parallel_from_flag`, `fill_queue`) and 5 (`ProviderLimit`, `UnboundUnit`, `native_subagents`); the native-subagents surface, section on `subagent_gate::state_lines(providers: &[Provider]) -> Vec<String>`.
- `stage_executor.rs`: `start_ready_stages` (the two reads of `self.config.max_parallel_sessions` and the `BlockReason::ConcurrencyLimit` block), `record_started`, `forget_unready`, `publish_scheduling_report`, `start_worktree_stage` (`pre_spawn_gates_passed`, whose provisioning gate runs plan 3's claim check, then `freeze_record_readable`, then `spawn_stage_agent`, which takes `stage` by value; the contract writer is started after it).
- `units::waits::note_stage_wait(work_dir, plan_id, secs)`; `units::admission::load`; `units::queue::{load, stages, update, is_unit_id}`; `units::request::{FixRequest, check_refusal, MAX_FIX_CHECKS}` (real in the skeleton); `units::attempt::write_fix_brief` (worker w3); `decide::fill::set_lane` (worker w1); `native_worker::admission::read_worktree_brief(work_dir, stage, brief_path, brief_sha256) -> Result<(PathBuf, Vec<u8>), String>`.
- `loom/src/orchestrator/core/inbox_drain/worker_control.rs`: the caller of `request_unit` (stage native-lane rewrites its Start arm); it holds the stage admission lock and has checked that the session owns the stage and the stage is `Executing`.
- `host_verify/submit_quiet_writers.rs` (the child module `writers` of `submit_quiet.rs`): `TreeWriters { out, native, contract_writer, started, quiet_key }`, `writing()` (true for `out`, `native` or `contract_writer`), `tree_writers(work_dir, stage_id, session_id)`. The worker-out refusal prints `out` line by line.

## The change

### stages.rs

- `stages_at_once(&self)`: `self.config.max_parallel_sessions` when `self.config.max_parallel_from_flag`, else `self.units.limits.stages_at_once` (the key `ceilings.max_parallel`, read again on every tick by `tick_units`, which runs before `start_ready_stages` in the same tick; DP11). The field's name is internal: no key of that name exists.
- `note_stage_started(&mut self, stage_id)`: when `self.units.capped_stages.remove(stage_id)` was true and `self.queued_since` holds the stage, `waits::note_stage_wait(&self.config.work_dir, plan_id, (Utc::now() - since).num_seconds().max(0) as u64)` with `plan_id = self.config.plan_id.as_deref().unwrap_or_default()`; a write error is a `warn!`.
- `provider_limits(work_dir)`: from `admission::load`, one `ProviderLimit` per provider whose `limit`, `cut_from` and `last_throttle_at` are all Some; None when there is none or the file cannot be read (a `debug!`).
- `unbound_units(work_dir)`: every entry of every queue of `queue::stages(work_dir)` whose worker is `Worker::Unbound { agent_type, since }`, sorted by stage then unit.

### stage_executor.rs

- `start_ready_stages`: `let max = self.stages_at_once();` once before the loop; the check and the `ConcurrencyLimit { running, max }` block use it; when the block is recorded, also `self.units.capped_stages.insert(stage_id.clone())`.
- `record_started`: call `self.note_stage_started(stage_id)` before `self.queued_since.remove(stage_id)`.
- `forget_unready`: also `self.units.capped_stages.retain(|id| ready_id_set.contains(id.as_str()))`: a stage that stopped being ready starts its wait over, as `queued_since` does.
- `start_ready_stages`: after the two lane notes are refreshed, set `self.units.native_providers` to the native providers (`Provider::Codex`, `Provider::Agy`, in that order) that some stage of the snapshot licenses (`stage.implementers.includes_codex()`, `includes_agy()`).
- `publish_scheduling_report`: `native_subagents: crate::native_worker::subagent_gate::state_lines(&self.units.native_providers)` (stage native-subagents' lines: subagents on, off by the user's key, or off with the reason; inert in this worktree), `provider_limits: super::unit_dispatch::provider_limits(&self.config.work_dir)` and `unbound_units: super::unit_dispatch::unbound_units(&self.config.work_dir)` in the report literal. Call `state_lines` only with a non-empty list: a plan whose stages license no native provider prints what it prints at 62beb743c.
- `start_worktree_stage`: after `freeze_record_readable` returned true and before `spawn_stage_agent` takes `stage`: `if !self.config.manual_mode { super::unit_dispatch::fill_queue(&self.config.work_dir, &stage)?; }` with a comment: the queue exists before the first spawn, so the spawn guard applies to it (DP1); plan 3's claim check ran in the pre-spawn gates above; `loom run --manual` ends after one tick, so a queue it wrote would refuse every writer and admit none. An error propagates: `start_ready_stages` logs it and retries the stage next tick.

### request.rs: request_unit (DP12)

`request_unit(work_dir, stage, session_id, request)`, the first failure being the `Err` text and nothing written:

1. `queue::is_unit_id(&request.unit_id)`, else `unit id '<id>' must match ^[a-z0-9][a-z0-9-]*$ and be at most 64 bytes`.
2. `check_refusal(&request.check)`: Some is the error.
3. `queue::load(work_dir, &stage.id)`: `Ok(None)` gives `stage '<id>' does not run its workers from a unit queue; spawn the fix worker yourself` (a stage without units runs as at the stage base); an error gives its text.
4. `read_worktree_brief(work_dir, stage, &request.brief_path, &request.brief_sha256)?`.
5. In `queue::update`: find the entry of that id.
   - None: push a new `Fix` entry: lane `Haiku` when `request.mechanical`, else `Sonnet`, through `decide::fill::set_lane`; `brief` the path `write_fix_brief` returns; `plan_brief` the same path (the request's own path is absolute, lies in the worktree and may change; a later attempt's brief starts from the copy); `check` the commands as `AcceptanceCriterion::Simple`; empty `after` and `owns`; `mechanical` as requested; attempt 1; `Waiting`; `refused` None; `drained_at = None`.
   - A review entry, whatever its state: refused with `'<id>' is a review; the daemon queues reviews, and after the queue has drained this session spawns them itself`.
   - A writer entry with `verdict == Some(Exhausted)` or `Some(Undecided)`, or one in `Waiting` whose `refused` is older than `REFUSED_GRACE_SECS` (its native start keeps being refused, and the watch has shown the session why): take it over: `kind = Fix`; the lane by the same rule; `brief` and `plan_brief` the fix brief path; `check` from the request; `attempt += 1`; `same_rung_requeues = 0`; `state = Waiting`; `verdict`, `worker`, `started_at`, `ready_since` and `refused` cleared; `owns`, `after` and `attempts` kept; `drained_at = None`.
   - Any other entry: `unit '<id>' is already queued in stage '<stage>' (<kind>, <state>); only a unit that is exhausted, undecided or cannot start may be taken over`.
   Write the fix brief (`attempt::write_fix_brief(work_dir, &stage.id, &request.unit_id, &bytes)`) inside the closure, after the checks of this step, so a refused request writes nothing.
6. `Ok(<unit id>)`. `session_id` is not stored: the caller checked it. A fix entry is placed on Claude only (AD4), so debugging never reaches Codex or agy (DP5).

### submit_quiet_writers.rs (DP10)

`TreeWriters` gains a last field `pub(crate) queued: Vec<String>`, with the doc comment: units of a daemon-run stage still pending (`units::queue::pending_writers`): queued and not spawned, queued again a rung up, or whose check is not final (an undecided entry included, until a fix request takes it over); never printed with `out`.

`tree_writers` sets it from `crate::units::queue::pending_writers(work_dir, stage_id)` (its one read of the queue; an unreadable queue gives one id and holds the gate). `writing()` is also true while `queued` is not empty. `started` and `quiet_key` are not changed: `started` is read only together with a quiet `writing()`, which a pending queue rules out, so a stage with units queued and none started is never "started and quiet"; and every attempt of a unit adds a start row or a native record, which the key already covers. Say both in a comment beside the line that sets `queued`. Every literal `TreeWriters {` in the tree (`rg -n "TreeWriters \{" loom/src loom/tests` at the stage base; after plans 1 to 3 the one literal is in `tree_writers` in `submit_quiet_writers.rs`, and none is in `verify_timing*.rs` or `gate_autorun_tests.rs`) gains `queued: Vec::new()`; give the list in your report. The files you own for that are named above; a literal in any other file is reported to the main agent before you edit it. `AutorunView` carries a `writing: bool` and no `TreeWriters`, so plan 1's two frozen contracts of the gate tick need no edit.

### verify_timing.rs: the refusal names queued units

Plan 1's `worker_refusal` refuses a check while `writing()` and prints each entry of `out`. With only queued units it would print an empty list and a closing line about a worker that does not exist. Add, after the `out` entries and the native blocker, one line per id of `queued`: `"\n  queued unit <id>"`, and when `out` is empty and `native` and `contract_writer` are None, replace the closing sentences by `These units are queued for this stage and have not returned: the gate runs when the queue has drained (loom subagents watch --queue). --force checks the tree as it stands, while a queued unit may still write it.` `--force` stays what it is, the override of this refusal; the text says what it means here. `worker_refusal` already prints a line and a closing sentence for `writers.contract_writer`: keep both.

## Tests to write

`stages_tests.rs` (build an `Orchestrator` as `stage_executor_tests.rs::orchestrator_for` does):

- `the_flag_binds_when_given`: `max_parallel_sessions: 2` with the flag set: 2, whatever the key says.
- `the_key_binds_without_the_flag`: flag false, `max_parallel_sessions: 2`, `limits.stages_at_once` 5: 5.
- `a_stage_held_by_the_bound_records_its_wait`: insert into `capped_stages` and `queued_since` 30 s ago, `note_stage_started`: `waits.json` holds one stage wait of about 30 s; a stage not capped records nothing.
- `working_limits_and_unbound_entries_reach_the_report`.
- `a_manual_run_fills_no_queue`: `manual_mode: true` and a stage with units: after `start_ready_stages` no queue file exists; without it one does. If the stage executor's tests cannot start a worktree stage at the stage base, extract the condition into a one-line method and test that.
- `native_providers_follow_the_licensing_stages`: a snapshot whose one stage licenses agy only: `[Agy]`; none: empty.

`request_tests.rs` (a temp repository with `.loom/work` and a stage worktree holding a brief; copy the fixture of `native_worker/admission_tests.rs`):

- `a_fix_request_queues_a_fix_entry_on_claude`: `Fix`, lane `sonnet`, agent `loom-software-engineer`; with `mechanical`, `haiku`; the brief file copied under the queue directory.
- `a_request_naming_an_exhausted_unit_takes_it_over`: attempt raised, owns kept, `Waiting` on Claude, `plan_brief` the stored fix brief; the same for an `Undecided` entry.
- `a_unit_whose_start_keeps_being_refused_is_taken_over`: `refused.since` 61 seconds ago: taken over, `refused` None; 10 seconds ago: refused, nothing written.
- `a_request_naming_a_review_is_refused`: an ended and a waiting review entry. Rejects a request that turns a review into a writer.
- `a_request_after_the_drain_clears_drained_at`.
- `a_request_naming_any_other_unit_is_refused`, and nothing is written.
- `a_stage_without_a_queue_refuses_a_fix_request`.
- `a_bad_unit_id_a_bad_check_or_a_changed_brief_is_refused`: `A/b`; nine check commands; a sha that does not match.

`submit_quiet_tests.rs` (add):

- `a_unit_queued_and_not_spawned_keeps_the_gate_from_starting`: a queue with one waiting writer entry and no subagent rows: `writing()` is true and `out` is empty. Rejects a predicate that reads the ledgers only.
- `an_unconfirmed_check_and_a_requeued_unit_keep_writing_true` and `a_drained_queue_does_not`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::stages
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::stage_executor
cargo test --manifest-path loom/Cargo.toml --lib units::request
cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::quiet
cargo test --manifest-path loom/Cargo.toml --lib commands::verify::
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/stage_executor.rs loom/src/orchestrator/core/unit_dispatch/stages.rs loom/src/units/request.rs loom/src/host_verify/submit_quiet.rs loom/src/host_verify/submit_quiet_writers.rs loom/src/orchestrator/core/unit_dispatch/stages_tests.rs loom/src/units/request_tests.rs loom/src/host_verify/submit_quiet_tests.rs
wc -l loom/src/orchestrator/core/stage_executor.rs loom/src/orchestrator/core/unit_dispatch/stages.rs loom/src/units/request.rs loom/src/host_verify/submit_quiet.rs loom/src/host_verify/submit_quiet_writers.rs
```

The fix-request tests call w1's `set_lane` and w3's `write_fix_brief`; both have returned when you start.

## Traps

- `crate::units` imports no `crate::commands` and no `crate::orchestrator`; `request.rs` reaches the brief reader through `crate::native_worker::admission`.
- `queued` never goes into `out`: `out` is printed to the session by the worker-out refusal, and a queued unit has no agent id.
- Keep `BlockReason::ConcurrencyLimit`'s text and fields: `scheduling_report_tests.rs` and the dashboards read them.
- The fill is idempotent and the relaunch of a stage for a handoff reaches it again: never empty or rewrite a queue there.

## Report

Files changed with line counts; the commands and results; every `TreeWriters` literal you edited; the refusal text as it prints for a stage whose only writer is a queued unit; lines added and deleted outside tests.
