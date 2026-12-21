# queue-skeleton / k2-lane-waits-admission

Lane: codex terra, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK2 (the lane table, real), SK5 and the admission surface's additions (types and file access real, transitions stubs), SK6's types (the throttle signal and the throttle-signals surface's stubs), DP8's record (`waits.json`, real), and `quota::pressure` (stubs). Every stub body is `todo!("replaced by stage <id>")` with each unread parameter named with a leading underscore.

## Files you own

- `loom/src/units/lane.rs`, `loom/src/units/lane_tests.rs` (new)
- `loom/src/units/waits.rs`, `loom/src/units/waits_tests.rs` (new)
- `loom/src/units/admission.rs`, `loom/src/units/admission_state_tests.rs` (new)
- `loom/src/units/throttle.rs`, `loom/src/units/throttle_claude.rs` (new)
- `loom/src/quota/mod.rs` (one line), `loom/src/quota/pressure.rs` (new)

## Read first

- `shared-types.md` sections `lane.rs`, `admission.rs`, `throttle.rs`, `waits.rs`.
- `admission/skeleton-surface.md` sections `quota/mod.rs`, `quota/pressure.rs`, `units/admission.rs`: additions (copy every declaration and doc comment).
- `throttle-signals/skeleton-surface.md` sections 1 and 2 (copy them; section 3 is worker k3's).
- `loom/src/codex.rs` (`CODEX_IMPLEMENTER_MODEL_{LUNA,TERRA,SOL,ASTRA}`) and `loom/src/agy/mod.rs` (`AGY_MODEL_{HELIUM,NEON,CARBON}`); the agent types and efforts in the frontmatter of `agents/loom-software-developer.md`, `agents/loom-software-engineer.md`, `agents/loom-senior-software-engineer.md` (compare with the table; report a difference, change nothing).
- Plan 3's `crate::models::stage::units::Lane`: its variants, `as_str`, `provider`, `is_floor`.
- `loom/src/native_worker/model.rs`: `Provider`. `loom/src/quota/mod.rs` and `quota/model.rs`: `ProviderQuota`.
- Worker k1's `units::queue::with_lock` (merge-list S8) and `loom/src/host_verify/store_fs.rs` `read_json`, `replace_file`, `open_root`.

## What to build

1. `lane.rs`: the code block of shared-types, `Place`, `Starts`, `RungSpec` and the table as one `const` array of `(Lane, RungSpec)` rows in the order of the table. `ladder` returns three `const` slices (Claude, Codex, agy), lowest first. `rung` is the index of the lane in its ladder. `spec` finds the row. `rung_up` is the next lane of the ladder or `None`. `entry_lane(from, to, mechanical)`: the place of `from`; for `to` Codex: `Floor` gives `CodexLuna` when `mechanical` else `CodexTerra`, `Top` gives `CodexSol`, `Middle` gives `CodexSol`; for Claude and agy the one lane of that place. `effort(lane, mechanical)`: the row's effort, `"medium"` when `mechanical` and the lane is `Haiku`, `CodexTerra` or `AgyHelium`. `native_provider`: `Codex` and `Agy` map to `Provider`, `Claude` to `None`. No `match` arm of this file uses `_` over `Lane`, so a variant plan 3 adds fails to compile here.
2. `waits.rs`: the types of shared-types, each `#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]` with `#[serde(deny_unknown_fields)]` (S4: `WaitReason` and `ShiftReason` derive `Debug, Clone, Copy, PartialEq, Eq` and no serde). `load(work_dir, plan_id)` reads `units/waits.json` with `store_fs::read_json` (bound 64 KiB): absent or another `plan_id` gives `Waits { plan_id, ..Default::default() }`; an unreadable file is `Err`. Each `note_*` runs under `queue::with_lock(work_dir, "units/waits.lock", ..)`: load (an unreadable file is an `Err` and nothing is written), add the seconds and one to the count (or one to the shift counter), write with `store_fs::replace_file` after `create_dirs(root, "units")`. Provider fields are chosen with a private `fn of_mut(waits: &mut Waits, p: Implementer) -> &mut ProviderWaits`.
3. `admission.rs`: shared-types' `ProviderAdmission` and `AdmissionState` (`Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize`, `deny_unknown_fields`, options skipped when `None`) with real `bound` (the lower of `ceiling` and `limit` among those that are `Some`), `of`, `of_mut`; `load(work_dir)` (`units/admission.json`, bound 64 KiB, absent `Ok(None)`), `save` (under `with_lock(work_dir, "units/admission.lock", ..)`, `replace_file`). Then every declaration of the admission surface's additions: `BACKOFF_HOLD_SECS`, `Ceilings`, `ProviderTick`, `TickFacts` with their real `of`/`of_mut` accessors, and the stubs `AdmissionState::with_ceilings`, `apply_ceiling`, `apply_ceilings`, `on_throttle`, `on_clean_end`, `apply_tick` with `todo!("replaced by stage admission")`. At the end `#[cfg(test)] #[path = "admission_state_tests.rs"] mod tests;`. Create no `admission_limit_tests.rs` and no `units/admission/` directory.
4. `throttle.rs`: `ThrottleSource` (`Debug, Clone, Copy, PartialEq, Eq`) and `ThrottleSignal` (`Debug, Clone, PartialEq`) of shared-types, then section 1 of the throttle-signals surface as written (the `#[path = "throttle_claude.rs"] mod claude;`, the `pub use`, `classify_text` with `todo!("replaced by stage throttle-signals")`). `throttle_claude.rs`: section 2 as written. Add no test module lines: stage `throttle-signals` adds them.
5. `quota/mod.rs`: `pub mod pressure;` beside `pub mod poller;`. `quota/pressure.rs`: the surface's file with underscored parameters and `todo!("replaced by stage admission")`.

## Tests to write

- `lane_tests.rs` (declared at the end of `lane.rs`): one test per lane, named `lane_<as_str with spaces as _>_row` (for example `lane_codex_terra_row`), asserting its `spec` (starts, effort, place), `rung` and `rung_up` against the table; `every_lane_has_one_row_on_its_own_ladder` (for all ten variants: `ladder(lane.provider())` contains it once and no other ladder does); `is_floor_agrees_with_place_floor`; one test per target provider for `entry_lane` over the three places (`entry_lane_into_claude`, `entry_lane_into_codex`, `entry_lane_into_agy`, each with `mechanical` false and true); `entry_lane_never_gives_codex_astra` and `entry_lane_gives_codex_luna_only_when_mechanical` (all ten `from` lanes, both flags); `effort_is_lowered_only_on_the_three_floor_lanes` and `effort_is_never_xhigh`.
- `waits_tests.rs`: `notes_add_up_per_provider_and_reason`; `a_record_of_another_plan_is_replaced_on_the_first_write`; `an_absent_record_loads_as_zeros`; `a_record_with_an_unknown_field_is_refused`; `a_symlinked_waits_file_is_refused`.
- `admission_state_tests.rs`: `a_fresh_state_has_no_bound`; `bound_is_the_lower_of_ceiling_and_limit`; `the_admission_file_round_trips`; `an_admission_file_with_an_unknown_field_is_refused`; `ceilings_and_tick_facts_pick_the_providers_field` (all three providers through `of` and `of_mut`).

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/units/admission/contract_tests.rs`, `loom/src/quota/pressure/contract_tests.rs`, `loom/src/units/throttle_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::lane
cargo test --manifest-path loom/Cargo.toml --lib units::waits
cargo test --manifest-path loom/Cargo.toml --lib units::admission
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

`waits` and `admission` compile once worker k1 has declared `with_lock`; write `lane.rs` first. If it has not yet, finish your edits, then report the first error and the commands still to run.

## Traps

- `QUOTA_PRESSURE_PERCENT` also exists in `orchestrator/signals/format/budget.rs` at 62beb743c; leave that one alone (stage `admission` deletes it).
- No default of this file bounds anything: a fresh `AdmissionState` is `None` everywhere (common.md, operator's rule).

## Report

Files changed; any difference between the lane table and the agent frontmatter or the model constants; lines added and deleted outside tests.
