# Brief: m0-mechanical-foundation

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes` (doc/plans/PLAN-loom-priority-fixes.md), Design item 1. Wave A, codex terra. No dependency inside the stage. Read `doc/plans/briefs/loom-priority-fixes/retry-bounds/stage.md` only if a decision below is unclear.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test.
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines, functions under 50 lines. No stubs, no TODO, no placeholder code. Reuse what exists.
- A `///` or `//!` line you add must be valid rustdoc (checked with `-D warnings`).
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## Files you own

- loom/src/handoff/schema/completion.rs, loom/src/handoff/schema/completion_validate.rs
- loom/src/handoff/completion/schema_tests.rs, shared_tests.rs, attest_tests.rs, checkpoint_tests.rs, conflict_tests.rs
- loom/src/handoff/generator/lookup_tests.rs, tests.rs, merge_tests.rs
- loom/src/status/data/completion_view/tests.rs, loom/src/status/data/criteria_results_tests.rs, loom/src/status/data/collector_tests.rs
- loom/src/stage_service/control_block_agent_tests.rs, loom/src/stage_service/control_block_gaps.rs
- loom/src/orchestrator/core/loop_recovery/park_tests.rs, loom/src/orchestrator/monitor/completion_blockers_tests.rs, loom/src/orchestrator/core/event_handler/recover_hung_tests.rs
- loom/src/host_verify/apply_rejection.rs
- loom/src/orchestrator/monitor/events.rs

## Read-only

Everything else. Frozen contract file `loom/tests/retry_bounds_contracts.rs` (does not exist yet; never create it).

## Interfaces pinned

```rust
// handoff/schema/completion.rs, on the struct CriterionResult (handoff schema, NOT verify::criteria::CriterionResult)
#[serde(default, skip_serializing_if = "std::ops::Not::not")]
pub held: bool, // the pass was held from an earlier job (RunOrigin::Kept), not run in this one

// orchestrator/monitor/events.rs
pub enum CompletionEscalation { Repeated, IdleBudgetExpired, CapacityExhausted, NoProgress, ReviewNoProgress }
```

## Steps

1. Add `held` to the handoff `CriterionResult`. In `completion_validate.rs` `hash_criteria`, keep the encoding `format!("{}={}", id, u8::from(passed))` byte for byte when `held` is false; when true encode `"{id}={passed as u8}:held"`. Acceptance: add one unit test in `loom/src/handoff/completion/schema_tests.rs`: a criterion without `held` hashes to the same digest as before (compare against a digest computed in the test by the old encoding) and a held one differs; a checkpoint JSON without the key deserializes with `held == false` and serializing a `held: false` value emits no `held` key.
2. Add `held: false` to every struct literal of that `CriterionResult`. The compiler decides: run `cargo check --manifest-path loom/Cargo.toml --all-targets` and fix each `missing field held` in the files you own. The known sites are the test files listed above and `control_block_gaps.rs` (its in-file tests). `verify::criteria::CriterionResult` is another type; never touch it.
3. `loom/src/host_verify/apply_rejection.rs` `criteria()`: set `held: outcome.origin == Some(RunOrigin::Kept)` (`RunOrigin` is in `super`; `CriterionOutcome.origin` is `Option<RunOrigin>`). This is the only change in that file.
4. `loom/src/orchestrator/monitor/events.rs`: add the two variants with one-line `///` docs (`NoProgress`: the stage's failed-run counter is spent; `ReviewNoProgress`: four counted full-change review rounds still leave a finding open). No `match` on this enum is exhaustive (`park.rs` uses `matches!`); confirm with `rg -n "CompletionEscalation" loom/src` and add arms only where the compiler demands them in files you own.

## Traps

- `held` must be skipped when false, or every stored checkpoint and its digest changes.
- Other rows run at the same time on other files; a compile error in a file you do not own is their in-flight edit. Rerun once; if it remains, report it.
- If `cargo check --all-targets` names a literal site in a file you do not own, report the path and do not edit it.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib -- handoff::completion::schema_tests
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; the literal sites you found beyond the list; check results; anything unresolved.
