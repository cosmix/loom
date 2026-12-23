Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w9-live-ports

Lane: codex sol, effort high; common.md rule 13 binds you, about 28 minutes. Wave 2: starts when w1-decide-lifecycle, w3-attempt-files and w10-check-streams have returned, in one message with w4-tick-stage, w5-tick-place, w6-executor-request-quiet and w8-check-jobs.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Item DP1 (the fill) and the live ports: each method of `LivePorts` binds the tick to the code of another stage or of an earlier plan. The tick's tests run on a fake, so a wrong binding here shows in no other worker's test.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch/live_ports.rs` (the main agent moved `LivePorts` and its stub `impl` here from `ports.rs`), `loom/src/orchestrator/core/unit_dispatch/live_ports_tests.rs`
- `loom/src/orchestrator/core/unit_dispatch/ports.rs` (the trait is pinned: you change it only when an import became unused)
- `loom/src/orchestrator/core/unit_dispatch/fill.rs`, `loom/src/orchestrator/core/unit_dispatch/fill_tests.rs`

## Read first (read-only)

- `skeleton-surface.md` section 1 (`ports.rs`, "Seams for plan 2", `fill.rs`), and the skeleton surfaces of stages `admission`, `claude-units` (the bind report), `native-lane` (`admit_unit`, `UnitStart`), `throttle-signals` (`claude_rows`, `proven_path`) and `native-subagents` (`family_record`), all in `doc/plans/briefs/native-units-and-admission/`.
- `loom/src/orchestrator/busy.rs::while_busy` and `BusyOp::{CodexLaneProbe, AgyLaneProbe}`, as `stage_executor.rs::refresh_codex_lane_note` uses them around `codex_backend::codex_lane()` and `agy::lane::agy_lane()` (the first call runs the sandbox probe).
- `loom/src/subagent_lifecycle/claude_running.rs`: `started_workers(work_dir, stage_id, session_id)`, `StartedWorker`, `proven_path`.
- `loom/src/verify/contracts/changes.rs::{stage_base, changed_paths}`, `git::worktree::WorktreeGit::pinned(repo_root, worktree)`, `verify::contracts::harness_matches(path, globs)`, `verify::contracts::store::load_freeze(work_dir, stage_id) -> Result<Option<FreezeRecord>>` (`files[].path`, relative to the stage's working directory) and `plan::regenerated::from_root(working_dir, entry)`.
- `loom/src/stage_service/observer.rs::stage_worktree_and_target(work_dir, stage) -> Result<(WorktreeGit, String)>`; `verify::review::{store::load_rounds, fingerprint::compute_local, coverage}`; `loom/src/daemon/server/observer.rs::observed_changes`, the pattern to copy.
- `loom/src/orchestrator/coherence.rs::contract_writer_runs(&Session)` and `live_contract_writer` in `loom/src/host_verify/submit_quiet_writers.rs`, which reads the same thing for the gate.
- Plan 2 at the stage base: `host_verify::test_jobs::{submit, load_result}`, `test_jobs::read_log_tail(work_dir, stage_id, job_id, max_bytes)`; worker w10's `test_jobs::{submit_as, load_streams}`. Plan 3: `crate::unit_claims::load(work_dir, stage_id) -> Result<Option<UnitClaims>>`, `UnitClaims::is_held(unit_id)` and `unit_claims::effective_units(work_dir, stage) -> Result<Vec<UnitSpec>>`; a unit absent from the record is not held.

## The change

### live_ports.rs: LivePorts

Each method is one call of what its doc comment names; none decides anything. Write the calls into the other stages in these path forms, which `integration-verify` searches for in this file: `bind::bind_starts(`, `throttle::claude_rows(`, `admission::admit_unit(`, `index::family_record(`, `test_jobs::submit_as(`, `test_jobs::load_streams(`. Specific points:

- `held_units`: the ids of `stage.unit_record.units` for which `unit_claims::load(..)?` holds and `is_held(id)` is true; no record holds nothing. It needs the stage's unit ids: load the stage with `load_stage`.
- `effective_units`: `crate::unit_claims::effective_units(work_dir, stage)`; the caller maps the paths.
- `claude_worker`: the `started_workers` row whose `agent_id` matches, its transcript proven with `claude_running::proven_path`; None otherwise.
- `native_unit`: `native_worker::index::invocation_state`, and `native_worker::store::read_cancel(&invocation_dir(..))` (an error reading the cancel request is no cancel request).
- `report_tail`: `Native { invocation_id }`: `attempt::native_report_tail`; `Claude { agent_id }`: `claude_worker` then `attempt::claude_report_tail`; otherwise None.
- `native_since`: `native_worker::index::unit_state(work_dir, stage_id, unit_id)` when its `manifest.created_at` is at or after `since`: its invocation id, whatever its phase.
- `test_streams`: `test_jobs::load_streams`, as a pair (worker w10).
- `submit_test`, `test_log_tail`, `due_files`: the three seams of plan 2 in `skeleton-surface.md` ("Seams for plan 2"). Bind each to the names that section gives, with the behaviour it states: `submit_test` maps `RefusalKind::Capacity` and `RefusalKind::NotLive` to `Full` and `RefusalKind::Permanent` to `Refused`, by the kind and never by matching text. `due_files` computes the fingerprint in this process (`compute_local`) and leaves out every file whose reason is `DueReason::NoLongerChanged`. If a name differs at the stage base, stop and report.
- `family_record`: every invocation of the entry's id in `native_worker::index::stage_units(work_dir, &stage.id)` (records that do not read are left out) created at or after the entry's first start (the earliest `started_at` of its `attempts` and of the entry itself; none: None), oldest first; `crate::native_worker::index::family_record(work_dir, &state, changed)` of each (inert in this worktree: None), the ones that are Some joined by a blank line; None when none is. Earlier attempts count: a child of attempt one wrote into the files attempt two passed with.
- `changed_paths`: `WorktreeGit::pinned(repo_root, worktree)`, `stage_base(&repo, work_dir)`, `changed_paths(&repo, worktree, &base)` with the worktree root, so that the paths are from the repository root; the repository root from `WorkDir::new(work_dir)?.repo_root()`. Then leave out the stage's own test scaffold, which the contract writer wrote and no unit owns: each `stage.contracts[].file`, each `stage.harness` entry (a glob: `harness_matches`) and each file of the freeze record, all mapped with `from_root(stage.working_dir or ".", ..)`. Without this every stage with contracts reports its contract files as stray.
- `contract_writer_out`: the session `stage.unit_record.contract_session` names, loaded with `fs::session_files::load_session_exact`, for which `contract_writer_runs` holds; false when none is named or its record cannot be read, as the gate's predicate answers.
- `admit_unit`: builds `native_worker::admission::UnitStart` from the `NativeStart`, with `provider: lane::native_provider(start.provider)` (None is an `Err` naming the provider).
- `lanes_available`: `(codex_lane() == CodexLane::Native, agy_lane() == AgyLane::Native)`, each inside `busy::while_busy` as `refresh_codex_lane_note` does.
- `provider_view`, `place`, `fresh_admission`, `apply_ceilings`, `apply_tick`: the functions of stage admission (`crate::units::{admission, place}`), with `reading_of(snapshot, provider)` and `PlaceInput::from_entry(entry, licensed)`.

`live_ports.rs` stays under 400 lines; move the helpers of `changed_paths` and `due_files` into private functions, each under 50 lines.

### fill.rs

`fill_queue(work_dir, stage)` (DP1): `Ok(false)` when `stage.unit_record.units` is empty (a stage without units runs as at the stage base) or `units::queue::load(..)?` is Some (a relaunch for a handoff, a crash or a deferred launch keeps the queue: it is the same stage attempt; reset, retry and a new worktree drop it). Otherwise `let units = decide::fill::rooted(crate::unit_claims::effective_units(work_dir, stage)?, stage.working_dir.as_deref());` and `queue::update(work_dir, &stage.id, |q| { q.units = decide::fill::fill_entries(&units); Ok(true) })`. The effective units are the plan's with every `loom stage units amend` of this stage attempt applied: a stage relaunched after an amend but before its first fill must not queue the paths the amend replaced. Worker w6 calls it in `stage_executor.rs` after the pre-spawn gates (plan 3's claim check runs there) and before the first agent is launched, under the stage admission lock `start_stage` holds.

## Tests to write

`fill_tests.rs`:

- `the_queue_exists_before_the_first_spawn`: a stage with units: `fill_queue` is true and the queue holds one waiting entry per unit.
- `the_fill_takes_the_amended_owns`: a unit-claims record that amends the unit's owns from `[a]` to `[b]`: the entry owns `[b]`. Rejects a fill from the stage record's units.
- `the_fill_maps_owns_from_the_working_directory`: `working_dir: Some("web")`, owns `src/cart/**`: the entry owns `web/src/cart/**`.
- `a_second_fill_changes_nothing`: after an entry was moved to `Started`, `fill_queue` is false and the queue is unchanged.
- `a_stage_without_units_gets_no_queue`.

`live_ports_tests.rs`, on `crate::host_verify::tests_complete_support::Fixture` (a temporary repository with a stage worktree, a state directory and helpers for review rounds):

- `changed_paths_leave_out_the_contract_scaffold`: a changed source file, a contract file, a file under a harness glob and a file of the freeze record: the source file alone. The same with `working_dir` set, where the contract's path is relative to it.
- `due_files_leave_out_a_file_the_stage_no_longer_changes`: a full round recorded over two changed files, then one of them restored to its base content and the other edited: the edited one alone. Rejects a scope that makes the reviewer's round malformed.
- `a_running_contract_session_is_out_and_a_finished_one_is_not`.
- `a_start_is_found_by_its_time`: an invocation record created after `since` is found when it runs and when it ended and released; one created before is not.
- `the_refusal_kinds_map_by_kind`: the mapping of the three `RefusalKind`s, tested on a private function that takes a `TestSubmission`.
- `a_held_unit_is_named_and_an_absent_record_holds_nothing`.

The other methods bind stubs in this worktree; the live tick tests of stage `doctrine` (unit `w7-live-tick`) and `integration-verify` run them.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::fill
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::live_ports
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch/ports.rs loom/src/orchestrator/core/unit_dispatch/live_ports.rs loom/src/orchestrator/core/unit_dispatch/fill.rs loom/src/orchestrator/core/unit_dispatch/live_ports_tests.rs loom/src/orchestrator/core/unit_dispatch/fill_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch/ports.rs loom/src/orchestrator/core/unit_dispatch/live_ports.rs loom/src/orchestrator/core/unit_dispatch/fill.rs
```

## Traps

- No production file outside `commands` and `cli` imports `crate::commands`.
- `verify::review::fingerprint::compute` is for other processes: it asks the project's daemon over its socket, which here is this process, and in a foreground run nothing answers there. Use `compute_local`.
- Never bend a binding to make it compile: a name that differs is reported.

## Report

Files changed with line counts; the commands and their results; every name of plans 2 and 3 and of the other stages as you bound it; each method that binds a stub in this worktree; lines added and deleted outside tests.
