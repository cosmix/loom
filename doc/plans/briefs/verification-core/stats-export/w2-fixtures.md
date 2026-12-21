Read doc/plans/briefs/verification-core/common.md first, in full: decision D2.6 and the rules bind you. This brief is otherwise self-contained.

# stats-export / w2-fixtures

Statements about the repository were read at 62beb743c, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code and no reader for an older record shape (an added field is optional on read through `#[serde(default)]`, the repository convention for additive fields, and `SCHEMA_VERSION` does not change); errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; comments and test names hold for a project in any language; no names of people, no home or scratch paths in code, tests or fixtures. You write no git and nothing under `.loom/`. Run no whole-suite command; the scoped commands below are yours.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

## Problem

Stage `stats-export` adds `StageStats.review_rounds: Option<u32>` and `PlanStatsRecord.languages: Option<Vec<String>>` (both `#[serde(default, skip_serializing_if = "Option::is_none")]`, `record.rs`, w1). `SCHEMA_VERSION` does not change and JSON seeds need no new key. Every Rust struct literal of the two types outside `loom/src/plan_stats/` must name the fields or the test crate does not compile. You make those edits and nothing else.

## Foundation the main agent applied before you started

The two fields exist in `record.rs` and `build.rs` sets them to `None`. The test crate stays red until w1 and you return; check with `cargo check --manifest-path loom/Cargo.toml --lib --tests` and read its errors for the sites below.

## Files you own

- loom/src/daemon/wire_plan_stats_tests.rs (a `PlanStatsRecord {` and a `StageStats {` literal)
- loom/src/commands/status/ui/tui/plan_overview_tests.rs (`record()`, and `stage()` and `skipped()`)
- loom/src/commands/status/web/model_tests_plan_stats.rs (`fixture_record()`, `skipped_stage()`, the `server` stage in `fixture_stages`)

Read-only: everything else, in particular `web/src/api/fixtures/plan-stats-snapshot.json` (w3 edits it; `model_tests_plan_stats.rs` compares your literal to it, so that test is red until w3 returns).

## Edits

- Every `StageStats` literal gets `review_rounds` and every `PlanStatsRecord` literal gets `languages`. Pinned values: in `model_tests_plan_stats.rs` the `server` stage has `Some(3)`, `skipped_stage()` `None`, `fixture_record()` `Some(vec!["rust".to_owned(), "typescript".to_owned()])`; every other literal `None`.
- No JSON seed changes: `global_stats/tests.rs`, `global_stats/contract_tests.rs`, `statistics_contract_tests.rs` and `status/web/tests/statistics.rs` stay as they are (archive rows without the keys still read).

## Planned edits of frozen tests

None. Search before you report, over every frozen file of the repository: `rg -n "PlanStatsRecord \{|StageStats \{" loom/src loom/tests --glob "*contract*"`; the only hits expected are `plan_stats/contract_tests.rs` and `plan_stats/agy_contract_tests.rs` (w1's). List any other hit.

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
rustfmt --edition 2021 loom/src/daemon/wire_plan_stats_tests.rs loom/src/commands/status/ui/tui/plan_overview_tests.rs loom/src/commands/status/web/model_tests_plan_stats.rs
cargo test --manifest-path loom/Cargo.toml --lib plan_overview
cargo test --manifest-path loom/Cargo.toml --lib wire_plan_stats
cargo test --manifest-path loom/Cargo.toml --lib global_stats
```

Run the test commands only when the crate's tests build (w1's edits are in). Otherwise finish your edits, then report the first error and the commands still to run; the orchestrator runs them. `model_tests_plan_stats` fails until w3 edits the web fixture; say so instead of changing the fixture.

## Report

Files changed, the sites edited, command output, any literal outside this list.
