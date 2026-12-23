# queue-skeleton / k5-tick

Lane: agy neon, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK8's tick: the module `orchestrator/core/unit_dispatch.rs` with its children as the dispatch surface pins them (types real, functions stubs, `tick_units` inert), its module line and its one call from the main loop, the orchestrator field and configuration flag it reads, and the calls of `units::queue::discard` at stage reset, retry and a new worktree.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch.rs` (new)
- `loom/src/orchestrator/core/unit_dispatch/check_jobs.rs`, `fill.rs`, `place_pass.rs`, `ports.rs`, `stage_pass.rs`, `stages.rs`, `fake_ports.rs` (all new)
- `loom/src/orchestrator/core/mod.rs`, `loom/src/orchestrator/core/run.rs`, `loom/src/orchestrator/core/orchestrator.rs`
- `loom/src/daemon/server/orchestrator.rs`, `loom/src/daemon/server/orchestrator_tests.rs`
- `loom/src/commands/run/foreground.rs`
- `loom/src/commands/stage/state/loop_recovery/mod.rs`, `loom/src/commands/stage/skip_retry.rs`
- `loom/src/orchestrator/core/spawn_setup.rs`, `loom/src/orchestrator/core/spawn_setup/tests.rs`
- `loom/src/commands/stage/state_host_job_tests.rs`, `loom/src/commands/stage/skip_retry_tests.rs` (one test each)

## Read first

- `dispatch/skeleton-surface.md` sections 1 and 4 (copy every declaration and doc comment of section 1).
- `queue-skeleton/merge-list.md` S5 (b) and S6.
- `loom/src/orchestrator/core/orchestrator.rs`: `OrchestratorConfig`, its `impl Default`, `Orchestrator`, `Orchestrator::new` (381 lines at 92a48901c).
- `loom/src/orchestrator/core/run.rs` `run_tick` (the sentinel `self.tick_native_workers();`); `orchestrator/core/native_workers.rs` `tick_native_workers` for the pattern of a tick method.
- `daemon/server/orchestrator.rs::orchestrator_config` and `commands/run/foreground.rs::foreground_orchestrator_config` (the sentinel `max_parallel_sessions,`).
- `loop_recovery/mod.rs::reset_and_cancel` (the call `crate::unit_claims::forget(..)` while `_admission` is held) and `skip_retry.rs::forget_attempt_records` with its caller `retry_in`, which holds the admission lock.
- The types the ports name: worker k1's `units::queue`, k2's `units::admission` and `units::throttle::ClaudeRead`, k3's `units::place`, k1's `units::bind::BindReport`, k6's `orchestrator::scheduling_report::{ProviderLimit, UnboundUnit}`, plan 2's `host_verify::test_jobs::{TestRequest, TestResult, TestSubmission}`.

## What to build

1. `unit_dispatch.rs`: section 1's code block, with these differences. Its first line after the module doc is `#![allow(dead_code, unused_imports)] // Nothing calls the scheduler yet: replaced by stage dispatch.` (S6). `tick_units` is

```rust
    /// One scheduler pass.
    /// Inert: does nothing until replaced by stage dispatch.
    pub(super) fn tick_units(&mut self) {
        let _ = &self.units;
    }
```

   Module lines in this order: `mod check_jobs; mod fill; mod place_pass; mod ports; mod stage_pass; mod stages; #[cfg(test)] mod fake_ports;`. The children files live in `orchestrator/core/unit_dispatch/`.
2. `ports.rs`: the surface's file whole, `admit_unit` and `NativeStart` included (S5 b: the port names `NativeStart`, a type of this file, and `native_worker::admission::AdmissionOutcome`, which exists at 62beb743c; it names no `UnitStart`). `impl UnitPorts for LivePorts` writes every method with `todo!("replaced by stage dispatch")` and underscored parameters.
3. `fill.rs`, `stage_pass.rs`, `check_jobs.rs`, `place_pass.rs`, `stages.rs`: the surface's signatures and types, bodies `todo!("replaced by stage dispatch")`. `fake_ports.rs`: the one doc line of the surface.
4. `core/mod.rs`: `mod unit_dispatch;` after `pub(crate) mod unit_claims_check;` (the module list is in name order); in `tests::create_test_config` the literal gains `max_parallel_from_flag: true,`.
5. `run.rs`: `self.tick_units();` on the line after `self.tick_native_workers();` in `run_tick`.
6. `orchestrator.rs`: the field `units` last in `Orchestrator` with the surface's doc comment; `units: Default::default(),` in `Orchestrator::new`; `OrchestratorConfig.max_parallel_from_flag` with the surface's doc comment and `max_parallel_from_flag: true,` in `impl Default`. `Orchestrator::new` is exactly 50 lines, the limit of a function: move the `enable_skill_routing` condition into `load_skill_index` (it returns `Option` already; it returns `None` first when the flag is off), so `new` reads `let skill_index = Self::load_skill_index(&config);`.
7. The two builders: `max_parallel_from_flag: daemon_config.max_parallel.is_some(),` and `max_parallel_from_flag: options.max_parallel.is_some(),` beside `max_parallel_sessions,`. Every other `OrchestratorConfig { .. }` literal (`rg -n "OrchestratorConfig \{" loom/src loom/tests`: about 55 at 62beb743c) ends in `..Default::default()` or `..defaults` except `create_test_config`; confirm it at the base and list any other in your report with the edit you made.
8. The two calls of section 4, each directly after the `crate::unit_claims::forget(..)` of its function: `reset_and_cancel` in `loop_recovery/mod.rs` (376 lines) and `forget_attempt_records` in `skip_retry.rs` (385 lines). Both run under an admission lock their caller holds: take no second one, it would block. One or two lines each, no comment.
9. `spawn_setup.rs::forget_for_new_worktree`: after the `unit_claims::forget` block and before the final `Ok(())`: `crate::units::queue::discard(work_dir, stage_id).context("cannot drop the unit queue of the stage")?;`. Unlike the claims, an error is the function's error: a surviving queue would report work as passed that went with the old worktree. The caller holds the stage admission lock: take no second one.

## Tests to write

- In `daemon/server/orchestrator_tests.rs`: `the_parallel_flag_decides_whether_the_bound_is_fixed`: `orchestrator_config` built from a daemon configuration with `max_parallel: Some(3)` gives `max_parallel_from_flag: true` and `max_parallel_sessions: 3`; with `None` it gives `false` and the default. Rejects a builder that leaves the field at its default.
- In `spawn_setup/tests.rs`: `only_a_new_worktree_drops_the_unit_queue`, over a temporary repository built as `target_hold_tests.rs::repo` builds it and `Orchestrator::resolve_worktree` as that file calls it: a queue file written with `units::queue::update` before the first call is gone after it, because the call created the worktree; written again, it is still there after a second call, which reuses the worktree (a handoff or a crash relaunch); after the worktree is removed (`git worktree remove --force`), a third call drops it. Rejects a discard on every start, and a queue that reports work as passed that went with a lost worktree.
- In `state_host_job_tests.rs`, beside `reset_forgets_the_unit_claims`: `reset_drops_the_unit_queue`. In `skip_retry_tests.rs`, beside `retry_clears_contract_session`: `retry_drops_the_unit_queue`. Each writes a queue file with `units::queue::update` and asserts that `units::queue::load` answers `None` after the command.
- No test of the stubs: the contracts pin them.

The contract writer's `mod unit_dispatch_contract_tests;` may be in `core/mod.rs` when you read it: keep it, add none, and leave the contract file alone.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core
cargo test --manifest-path loom/Cargo.toml --lib daemon::server
cargo test --manifest-path loom/Cargo.toml --lib commands::stage
cargo test --manifest-path loom/Cargo.toml --test maintainability
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

Start after workers k1, k2, k3 and k6 have reported: `ports.rs` and `stages.rs` name their types. Nothing here names a type of worker k4.

## Traps

- `tick_units` runs on every daemon tick of every existing test. It must do nothing and print nothing.
- `orchestrator.rs` is near the size limit (382 lines): the field, its doc and the config field add about eleven lines. If the file would pass 400, stop and report.
- A stage relaunched for a handoff, a crash or a deferred launch keeps its queue: add `discard` only to reset, retry and a new worktree.

## Report

Files changed; the `OrchestratorConfig` literals you edited; lines added and deleted outside tests.
