# queue-skeleton / k5-tick

Lane: agy neon, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK8's tick: the module `orchestrator/core/unit_dispatch.rs` with its children as the dispatch surface pins them (types real, functions stubs, `tick_units` inert), its module line and its one call from the main loop, the orchestrator field and configuration flag it reads, and the two calls of `units::queue::discard` at stage reset and retry.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch.rs` (new)
- `loom/src/orchestrator/core/unit_dispatch/check_jobs.rs`, `fill.rs`, `place_pass.rs`, `ports.rs`, `stage_pass.rs`, `stages.rs`, `fake_ports.rs` (all new)
- `loom/src/orchestrator/core/mod.rs`, `loom/src/orchestrator/core/run.rs`, `loom/src/orchestrator/core/orchestrator.rs`
- `loom/src/daemon/server/orchestrator.rs`, `loom/src/daemon/server/orchestrator_tests.rs`
- `loom/src/commands/run/foreground.rs`
- `loom/src/commands/stage/state/loop_recovery/mod.rs`, `loom/src/commands/stage/skip_retry.rs`

## Read first

- `dispatch/skeleton-surface.md` sections 1 and 4 (copy every declaration and doc comment of section 1).
- `queue-skeleton/merge-list.md` S5 (b) and S6.
- `loom/src/orchestrator/core/orchestrator.rs`: `OrchestratorConfig`, its `impl Default`, `Orchestrator`, `Orchestrator::new` (366 lines at 62beb743c).
- `loom/src/orchestrator/core/run.rs` `run_tick` (the sentinel `self.tick_native_workers();`); `orchestrator/core/native_workers.rs` `tick_native_workers` for the pattern of a tick method.
- `daemon/server/orchestrator.rs::orchestrator_config` and `commands/run/foreground.rs::foreground_orchestrator_config` (the sentinel `max_parallel_sessions,`).
- `loop_recovery/mod.rs::reset_and_cancel` (the call `reset_under_admission(..)?;` while `_admission` is held) and the function of `skip_retry.rs` holding the sentinel `"stage retried"`.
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
4. `core/mod.rs`: `mod unit_dispatch;` after `mod tick_state;`; in `tests::create_test_config` the literal gains `max_parallel_from_flag: true,`.
5. `run.rs`: `self.tick_units();` on the line after `self.tick_native_workers();` in `run_tick`.
6. `orchestrator.rs`: the field `units` last in `Orchestrator` with the surface's doc comment; `units: Default::default(),` in `Orchestrator::new`; `OrchestratorConfig.max_parallel_from_flag` with the surface's doc comment and `max_parallel_from_flag: true,` in `impl Default`.
7. The two builders: `max_parallel_from_flag: daemon_config.max_parallel.is_some(),` and `max_parallel_from_flag: options.max_parallel.is_some(),` beside `max_parallel_sessions,`. Every other `OrchestratorConfig { .. }` literal (`rg -n "OrchestratorConfig \{" loom/src loom/tests`: about 55 at 62beb743c) ends in `..Default::default()` or `..defaults` except `create_test_config`; confirm it at the base and list any other in your report with the edit you made.
8. `loop_recovery/mod.rs::reset_and_cancel`: after `reset_under_admission(..)?;` and while the admission lock is held, `crate::units::queue::discard(work_dir, stage_id)?;`. `skip_retry.rs`: after the `update_stage(..)?;` of the function holding `"stage retried"` and before the host-job cancel, `{ let _admission = crate::fs::stage_admission::lock(work_dir, stage_id)?; crate::units::queue::discard(work_dir, stage_id)?; }`. Read both functions first: when the retry function already holds the admission lock at that point, call `discard` under it and report it.

## Tests to write

- In `daemon/server/orchestrator_tests.rs`: `the_parallel_flag_decides_whether_the_bound_is_fixed`: `orchestrator_config` built from a daemon configuration with `max_parallel: Some(3)` gives `max_parallel_from_flag: true` and `max_parallel_sessions: 3`; with `None` it gives `false` and the default. Rejects a builder that leaves the field at its default.
- No test of the stubs: the contracts pin them.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core
cargo test --manifest-path loom/Cargo.toml --lib daemon::server
cargo test --manifest-path loom/Cargo.toml --lib commands::stage
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

Start after workers k1, k2, k3 and k6 have reported: `ports.rs` and `stages.rs` name their types. Nothing here names a type of worker k4.

## Traps

- `tick_units` runs on every daemon tick of every existing test. It must do nothing and print nothing.
- `orchestrator.rs` is near the size limit (366 at 62beb743c): the field, its doc and the config field add about nine lines. If the file would pass 400, stop and report.
- A stage relaunched for a handoff, a crash or a deferred launch keeps its queue: add `discard` only to reset and retry.

## Report

Files changed; the `OrchestratorConfig` literals you edited; whether the retry function already held the admission lock; lines added and deleted outside tests.
