# w1-exclusive: TruthCheck.exclusive and every struct literal

Read `doc/plans/briefs/verification-core/common.md` in full first. Stage `verification-skeleton` of plan `verification-core`: it merges the shared types, registrations and stubs that four later stages touch, so they run side by side. A stub is `todo!("replaced by stage <id>")` behind an entry point nothing reaches before that stage merges. You settle no design question: where this brief is silent or the tree contradicts it, stop and report.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

Statements about the repository were read at commit 62beb743c; the files named here are identical at 3d7d3271f. Plan 1 rewrites `loom/src/host_verify/{mod,child,child_complete,store,history}.rs` and `loom/src/plan_stats/{record,gates}.rs` before this stage runs: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. A listed name that is missing at the stage base: stop and report the name you found.

Rules: production files at most 400 lines, functions at most 50 (`wc -l` each file you grow; over the limit, report instead of editing past it). Compile with `cargo check --manifest-path loom/Cargo.toml --lib --profile test`; format only your own files with `rustfmt --edition 2021 <files>`. Never run clippy, the whole suite or a formatter over the project. Never run git commit or loom stage commands. Edit only the files under "Files you own". No fetch, no install.

Two files that held a literal at 3d7d3271f are not yours and not in the stage's files: `loom/src/host_verify/child_kept_tests.rs` and `tests_kept_vouched.rs`. Plan 1 deletes both. If either exists at the stage base, stop and report; edit neither.

## Files you own

- `loom/src/models/stage/checks.rs`
- `loom/src/models/stage/mod.rs` (only the line `#[cfg(test)] mod exclusive_contract_tests;` that the contract scaffold adds before you start: keep it, change nothing else)
- `loom/src/host_verify/tests_runner_recovery.rs`
- `loom/src/verify/budget.rs`
- `loom/src/models/stage/methods_tests.rs`
- `loom/src/verify/contracts/format_gate_tests.rs`
- `loom/src/commands/stage/contracts/freeze_tests.rs`
- `loom/src/verify/criteria/tests/shared_assertion_tests.rs`
- `loom/src/verify/criteria/tests/cache_input_runner_tests.rs`
- `loom/src/verify/criteria/tests/cache_contract_tests.rs`
- `loom/src/verify/criteria/tests/criterion_timeout_tests.rs`
- `loom/src/verify/criteria/tests/runner_tests.rs`
- `loom/src/verify/criteria/criterion_eval.rs`
- `loom/src/verify/goal_backward/truths.rs`
- `loom/src/verify/before_after_tests.rs`
- `loom/src/plan/schema/host_paths/tests.rs`
- `loom/src/plan/schema/tests/acceptance_tests.rs`
- `loom/src/plan/schema/tests/base_tree_tests.rs`
- `loom/src/plan/tests/amendment_wiring_tests.rs`
- `loom/src/orchestrator/monitor/judge_watchdog_timeout_tests.rs`
- `loom/src/orchestrator/core/provision_gate_tests.rs`
- `loom/src/fs/tests_stage_loading_fields.rs`
- `loom/src/fs/tests_stage_loading_round_trip.rs`
- `loom/tests/token_optimization_contracts.rs`

## Task

Add `exclusive: bool` to `TruthCheck` (`loom/src/models/stage/checks.rs`) and add `exclusive: false,` to every struct literal of `TruthCheck`. The field is read by stage `check-concurrency` and taught by `doctrine`; you add no reader, no validation and no documentation.

### The field

Copy the `WiringCheck.literal` pattern of the same file. Add as the last field of `TruthCheck`, after `description`:

```rust
    /// Run this criterion alone: it waits for every check slot and holds them
    /// all while it runs. Absent from the serialised form when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exclusive: bool,
```

Do not add the field to `CriterionContract` (`loom/src/verify/criteria/cache_contract.rs`) and do not edit that file: it copies fields explicitly, so an old criterion's digest stays unchanged, and `contract_digest_is_stable` there pins it. Do not edit any other file for the field: `Stage`, `copy_shared_stage_fields!` and `definition_from_stage` clone whole values, and `check_definition_hash` serialises the criterion, which the `skip_serializing_if` keeps byte-identical for every existing criterion.

### Struct literals

`rg -n 'TruthCheck \{' loom` at 62beb743c finds 53 lines. 8 are function signatures returning `TruthCheck` or `&mut TruthCheck` and 1 is the definition and 1 is the impl: no edit. 43 are struct literals in 26 files. One, `loom/src/verify/contracts/format_gate.rs:225`, ends in `..check.clone()` and needs no edit (it keeps the field of the check it copies). The 42 others get `exclusive: false,` beside the other fields. Where a literal ends in `..Default::default()` or another spread of a `TruthCheck`, leave it. A literal followed by `..Stage::default()` is a `Stage` literal that contains the `TruthCheck` literal: the edit goes inside the `TruthCheck` braces.

Sites (file: lines at 62beb743c; re-run the `rg` at the stage base, it is the list that counts; a file you do not find any longer is skipped, a new literal is added):

```text
loom/src/host_verify/tests_runner_recovery.rs: 94, 118
loom/src/verify/budget.rs: 83
loom/src/models/stage/methods_tests.rs: 18
loom/src/verify/contracts/format_gate_tests.rs: 271
loom/src/commands/stage/contracts/freeze_tests.rs: 184
loom/src/verify/criteria/tests/shared_assertion_tests.rs: 11
loom/src/verify/criteria/tests/cache_input_runner_tests.rs: 68
loom/src/verify/criteria/tests/cache_contract_tests.rs: 17   (FROZEN contract test; the one listed edit)
loom/src/verify/criteria/tests/criterion_timeout_tests.rs: 13
loom/src/verify/criteria/tests/runner_tests.rs: 83
loom/src/verify/criteria/criterion_eval.rs: 162
loom/src/verify/goal_backward/truths.rs: 63, 90, 118, 148, 176, 206, 234, 261, 289, 313
loom/src/verify/before_after_tests.rs: 11, 35, 60, 97, 144, 168, 177
loom/src/plan/schema/host_paths/tests.rs: 219, 228
loom/src/plan/schema/tests/acceptance_tests.rs: 151
loom/src/plan/schema/tests/base_tree_tests.rs: 31
loom/src/plan/tests/amendment_wiring_tests.rs: 240
loom/src/orchestrator/monitor/judge_watchdog_timeout_tests.rs: 9
loom/src/orchestrator/core/provision_gate_tests.rs: 146
loom/src/fs/tests_stage_loading_fields.rs: 60
loom/src/fs/tests_stage_loading_round_trip.rs: 36, 51
loom/tests/token_optimization_contracts.rs: 32   (FROZEN contract test; the one listed edit)
```

Two files are frozen contract tests (`cache_contract_tests.rs` ends in `contract_tests.rs`; `token_optimization_contracts.rs` ends in `contracts.rs`). The one edit allowed in each is the added `exclusive: false,` line; change no assertion. None of these files is in the territory of a side-by-side stage (the adapter stages, `review-coverage`).

### Tests (in `checks.rs`, beside `timeout_secs_round_trips_through_yaml_and_overrides_the_default`)

- `exclusive_is_absent_from_the_yaml_when_false`: serialise an `AcceptanceCriterion::Extended` with `exclusive: false` (copy the `!yaml.contains("timeout_secs")` assertion style of the existing test) and assert `!yaml.contains("exclusive")`.
- `exclusive_true_round_trips_through_yaml`: parse `command: "x"\nexclusive: true` as `AcceptanceCriterion`, assert `Extended(check)` with `check.exclusive`, serialise, assert it contains `exclusive: true`, parse again and assert equality.
- `a_criterion_without_exclusive_parses_as_false`: the field defaults to false.

## Order and seam

Add the field and fix all literals in one pass; the crate does not compile between those two steps. Other workers' compile errors `missing field exclusive` are yours until you return.

## Commands

```text
rg -n 'TruthCheck \{' loom
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib models::stage::checks
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::tests::cache_contract_tests
cargo check --manifest-path loom/Cargo.toml --tests
rustfmt --edition 2021 --check <each file you edited>
```

## Report

Files changed; the commands you ran with their results; anything the tree contradicted; assumptions; any file outside your list that needed an edit (name it, do not edit it).
List every literal site you edited, by file and count, and any new literal you found that is not in the list above.
