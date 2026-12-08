# W1: run facts on a criterion outcome

Tier: `loom-software-developer` (haiku, effort high). Runs alone first; W2 and W3 start after you report.

Line numbers are as of authoring; locate code by the symbol named beside them.

## Goal

Every recorded acceptance outcome says how long the criterion took and where its pass came from.
Nothing reads the new fields in this unit; W2 and the gate-stats stage do.

## Files you own

- `loom/src/host_verify/mod.rs`
- `loom/src/host_verify/child_progress.rs`
- every file that builds a `CriterionOutcome { ... }` literal (list below), for the two added lines only
- `loom/src/host_verify/tests_outcome_facts.rs` (new) and its `mod` line in `loom/src/host_verify/mod.rs`

Read-only: everything else. Never edit `loom/src/host_verify/kept_contract_tests.rs` or
`loom/src/commands/plan/verify/dry_run_breadth_contract_tests.rs` (frozen contract files).

## Steps

1. `loom/src/host_verify/mod.rs`, next to `CriterionOutcome` (`rg -n 'pub struct CriterionOutcome' loom/src/host_verify/mod.rs`), add:

   ```rust
   /// Where an acceptance outcome's result came from.
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "lowercase")]
   pub enum RunOrigin {
       /// The command ran in this job.
       Ran,
       /// A pass on an unchanged tree was read from the pass cache.
       Cached,
       /// A pass of the stage's previous completion run was kept.
       Kept,
   }
   ```

2. Add two fields at the end of `CriterionOutcome`, each with
   `#[serde(default, skip_serializing_if = "Option::is_none")]`, copying the attribute style of the existing `log` field:

   ```rust
   /// Wall time of the command in milliseconds; absent for a check that is not an acceptance command.
   pub duration_ms: Option<u64>,
   /// Where the result came from; absent for a check that is not an acceptance command.
   pub origin: Option<RunOrigin>,
   ```

   The struct keeps `#[serde(deny_unknown_fields)]`. A stored outcome without the two keys must still parse, and an outcome with both `None` must serialize exactly as before.

3. Find every literal: `rg -n 'CriterionOutcome \{' loom/src loom/tests`. At the time of planning this lists about 35 sites in:
   `loom/tests/criteria_authoring_contracts/support.rs`, `loom/tests/daemon_completion_contracts.rs`,
   `loom/src/status/data/contract_testing_tests.rs`, `loom/src/status/data/verdict_completion_tests.rs`,
   `loom/src/commands/verify_timing_tests.rs`, and under `loom/src/host_verify/`: `freeze_format.rs`,
   `tests_wait_freeze.rs`, `tests_store.rs`, `child_contracts.rs`, `tests_wait.rs`, `child_complete.rs`,
   `tests_freeze_static.rs`, `store.rs`, `tests_wait_live_log.rs`, `mod.rs`, `child.rs`, `child_progress.rs`,
   `tests_complete_support.rs`, `child_base.rs`, `verdict_complete_tests.rs`, `tests_goal_gaps.rs`.
   Trust the `rg` output over this list: sibling plans may have added literal sites since planning (for example under `loom/src/host_verify/`). In every literal except the one in step 4 add `duration_ms: None,` and `origin: None,`.
   A literal that uses `..other` struct update needs nothing. Change nothing else in those files.
   If a literal sits in a file under `loom/tests/` that is a frozen contract of another plan, it still compiles only with the two lines; add them and name the file in your report.

4. `loom/src/host_verify/child_progress.rs`, `Progress::acceptance` (about lines 53-65). The outcome literal there becomes:

   ```rust
   duration_ms: Some(u64::try_from(result.duration.as_millis()).unwrap_or(u64::MAX)),
   origin: Some(if result.cached { RunOrigin::Cached } else { RunOrigin::Ran }),
   ```

   Import `RunOrigin` beside the existing `CriterionOutcome` import. `result` is a `&CriterionResult`
   (`loom/src/verify/criteria/result.rs`): `duration: Duration`, `cached: bool`.

5. New `loom/src/host_verify/tests_outcome_facts.rs`, declared in `mod.rs` as the other `tests_*.rs` files are
   (`#[cfg(test)] mod tests_outcome_facts;`). Three tests, each under 50 lines:
   - an outcome JSON without `duration_ms` and `origin` deserializes with both `None`;
   - an outcome with both `None` serializes to JSON that has neither key;
   - `RunOrigin::Kept` serializes as the string `"kept"` and `{"origin":"other"}` fails to parse.

## Acceptance for this unit

```bash
cargo check --manifest-path loom/Cargo.toml --lib --message-format short
cargo check --manifest-path loom/Cargo.toml --test daemon_completion_contracts --test freeze_static_gate_contracts --test plan_lints_contracts --message-format short
```

Both pass. Run nothing wider. The second command also compiles `loom/tests/criteria_authoring_contracts/support.rs`.

The crate's lib test target cannot compile in this unit. After the contract freeze, `loom/src/host_verify/mod.rs` declares `#[cfg(test)] mod kept_contract_tests;` and `loom/src/commands/plan/verify.rs` declares the breadth contract module, and each names a module that does not exist yet (`crate::host_verify::kept`, `dry_run_breadth`). `cargo test --lib` and `cargo check --all-targets` compile only once W2 has written `loom/src/host_verify/kept.rs` and W3 has written `loom/src/commands/plan/verify/dry_run_breadth.rs`. You write `tests_outcome_facts.rs` but cannot run it; W2 runs it. You create neither `kept.rs` nor `dry_run_breadth.rs`.

No compiler checks the literals you edit in `*_tests.rs` and `tests_*.rs` files in this unit: re-read every one of them after editing.

## Traps

- File limit 400 lines and function limit 50 lines for non-test files (`cargo test --test maintainability` enforces it at the gate). `loom/src/host_verify/mod.rs` is 268 lines, `child.rs` 345.
- Do not add `Default` to `CriterionOutcome` and do not add a constructor: the literals stay literals.
- Run `cargo fmt --manifest-path loom/Cargo.toml --all` before reporting.

## Report

Files changed, the two commands and their results, any literal site that was not in the list above, which test files you edited without a compile check.
