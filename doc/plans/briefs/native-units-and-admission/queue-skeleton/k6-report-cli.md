# queue-skeleton / k6-report-cli

Lane: agy helium, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

SK8's last two items in this stage: `SchedulingReport.provider_limits` with the dispatch surface's second list (`unbound_units`) and the native-subagents surface's field (`native_subagents`), each rendered as one alert line on every status surface; and the clap entry and entry function of `loom hook unit-claim` (stub).

## Files you own

- `loom/src/orchestrator/scheduling_report.rs`
- `loom/src/orchestrator/scheduling_report_units.rs` (new), `loom/src/orchestrator/scheduling_report_units_tests.rs` (new)
- `loom/src/orchestrator/scheduling_report_subagents.rs` (new; stage `native-subagents` fills it)
- `loom/src/orchestrator/scheduling_report_tests.rs`
- `loom/src/orchestrator/core/stage_executor.rs` (one literal)
- `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, `loom/src/commands/hook/mod.rs`, `loom/src/commands/hook/unit_claim.rs` (new), `loom/src/commands/hook/idle_stop_units.rs` (new)

## Read first

- `dispatch/skeleton-surface.md` section 5; `native-subagents/skeleton-surface.md` section 11 (the `SchedulingReport` field and the `subagents` module); `claude-units/skeleton-surface.md` section 4.
- `loom/src/orchestrator/scheduling_report.rs` (271 lines at 92a48901c): `SchedulingReport` (derives `Default`), `alerts`, `Alert`, `Severity`, the `#[path]` module lines; `scheduling_report_agy.rs` for the pattern of one alert module and its test.
- `orchestrator/core/stage_executor.rs::publish_scheduling_report` (the full `SchedulingReport {` literal).
- `cli/types_ops.rs` enum `HookCommands` (variant `WorkerBrief`), `cli/dispatch.rs` `dispatch_hook`, `commands/hook/mod.rs`.

## What to build

1. `scheduling_report.rs`: the types `ProviderLimit` and `UnboundUnit` of the dispatch surface, and the three fields on `SchedulingReport` after `agy_lane_unavailable`, in this order with these attributes: `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub native_subagents: Vec<String>,` (doc comment of the native-subagents surface), `#[serde(default, skip_serializing_if = "Option::is_none")] pub provider_limits: Option<Vec<ProviderLimit>>,` (doc: `/// AD1: the working limits that stand, from admission.json; None while none does.`), `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub unbound_units: Vec<UnboundUnit>,` (doc: `/// CU3: queue entries whose Claude start could not be tied to them.`). Module lines beside the others: `#[path = "scheduling_report_subagents.rs"] mod subagents;`, `#[path = "scheduling_report_units.rs"] mod units_alerts;`. In `alerts`, right after `alerts.extend(agy::agy_lane_alert(&report));`: `alerts.extend(units_alerts::limit_alerts(&report)); alerts.extend(units_alerts::unbound_alerts(&report)); alerts.extend(subagents::subagent_alerts(&report));`.
2. `scheduling_report_units.rs` (real): `pub(super) fn limit_alerts(report: &SchedulingReport) -> Vec<Alert>`, one `Severity::Info` alert per limit, text `format!("{provider}: working limit {limit} since {at}, cut from {cut_from} after a throttle")` with `provider` the `Implementer`'s `Display` and `at` the signal time formatted `%Y-%m-%dT%H:%M:%SZ`; `pub(super) fn unbound_alerts(report: &SchedulingReport) -> Vec<Alert>`, one `Severity::Info` alert per entry, text `format!("{stage}/{unit}: its {agent_type} start could not be tied to the unit since {since}; it ends when every unbound {agent_type} worker of the session has returned")`, same time format. At the end `#[cfg(test)] #[path = "scheduling_report_units_tests.rs"] mod tests;`.
3. `scheduling_report_subagents.rs` (inert):

```rust
//! NS3: one alert line per native provider's subagent state.

use super::{Alert, SchedulingReport};

/// The `native_subagents` lines as alerts.
/// Inert: no line until replaced by stage native-subagents.
pub(super) fn subagent_alerts(report: &SchedulingReport) -> Vec<Alert> {
    let _ = report;
    Vec::new()
}
```

4. Literals: `stage_executor.rs` (`publish_scheduling_report`) and `scheduling_report_tests.rs` (the one literal without `..SchedulingReport::default()`) gain `native_subagents: Vec::new(), provider_limits: None, unbound_units: Vec::new(),`. Search `rg -n "SchedulingReport \{" loom/src` at the base; every other literal ends in `..SchedulingReport::default()` at 62beb743c.
5. `loom hook unit-claim`: the claude-units surface's section 4 exactly: the hidden variant `UnitClaim` after `WorkerBrief` with its doc comment, the import `use crate::commands::hook::unit_claim::unit_claim;` at the top of `cli/dispatch.rs`, beside `use crate::commands::hook::idle_stop::emit_idle_stop;`, and the arm `HookCommands::UnitClaim => unit_claim(),` in `dispatch_hook` (import it and call it bare: the path form `hook::unit_claim::unit_claim()` gives the source graph no edge, and a `reachable` check of stage `claude-units` needs one), `pub mod unit_claim;` in name order in `commands/hook/mod.rs`, and the new file as that section gives it: `unit_claim`, `ClaimVerdict`, `decide` and `envelope`, each body `todo!("replaced by stage claude-units")`, under the file's `#![allow(dead_code)]` line with its marker comment. Then section 4a: `mod idle_stop_units;` in `commands/hook/mod.rs` and the file `idle_stop_units.rs` as written there. The contracts of stage `claude-units` are proved red in a checkout of that stage's base, so every function they call must exist after this stage.

## Tests to write (`scheduling_report_units_tests.rs`)

- `a_standing_limit_renders_one_info_line` (exact text for codex, limit 2, cut from 5, at 2026-12-20T10:00:00Z).
- `an_unbound_unit_renders_one_info_line` (exact text).
- `a_report_without_limits_renders_no_unit_line`.
- `a_report_without_the_new_fields_serialises_as_before`: `serde_json::to_value(SchedulingReport::default())` has the key `blocked` only; a report JSON written before this change (with `blocked` and `codex_lane_unavailable` only) reads back. Rejects a field written without `skip_serializing_if`.
- `alerts_show_a_standing_limit_while_the_daemon_runs`: `write` a report with one limit into a temp work directory and call `alerts(work_dir, true)`; the line is present. Read the existing tests of `scheduling_report_tests.rs` for how they stand up the running-daemon condition and copy it.

Contract files (merge list, "Contract files the skeleton declares"): you declare and create, each with one doc line and its `#[cfg(test)] mod` line in the parent the table names: `loom/src/plan_stats/wait_contract_tests.rs`, `loom/src/commands/hook/unit_claim_contract_tests.rs` and `loom/src/commands/hook/idle_stop_units_contract_tests.rs` (both lines in `commands/hook/mod.rs`), `loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs`, `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs`. The parent files of those lines are yours for that line.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report
cargo run --manifest-path loom/Cargo.toml -q -- hook unit-claim --help
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
```

## Traps

- `scheduling.json` is read by the TUI, `loom status` and the web dashboard through `alerts`; no web schema reads the report's fields, so nothing under `web/` changes. Confirm with `rg -n "provider_limits|unbound_units|native_subagents" web/src` and report a hit.
- `cli/types_ops.rs` is at 383 lines at 92a48901c; the variant adds five.

## Report

Files changed; lines added and deleted outside tests.
