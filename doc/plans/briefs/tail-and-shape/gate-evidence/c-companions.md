Read doc/plans/briefs/tail-and-shape/common.md first.

# c-companions: record the contract output, keep it out of the failure fingerprint

Tier: agy helium (gemini-helium, effort high), queued with `--after codex:a-excerpt-core --after agy:b-report-causes`. You start after workers a-excerpt-core and b-report-causes have both reported: you call two items the first adds, and the test profile (which your tests need) compiles only once the frozen contract modules of the other two workers resolve.

## Problem

Worker a-excerpt-core adds `ContractVerdict::failure_summary` and `OUTPUT_LABEL`. Two host_verify files must use them. `child_contracts.rs::record_check` builds a contract's summary by hand and has to call `failure_summary` instead, so the output block reaches the stored `CriterionOutcome`. `run_fingerprint.rs::failing_fingerprint` hashes each failed outcome's whole summary; output of a test run carries per-run values (thread ids, temp paths, ports), so two identical failures would hash differently and the run limit of a failing check loop would never fire. It must hash the summary only up to `OUTPUT_LABEL`.

## Files you own

- loom/src/host_verify/child_contracts.rs
- loom/src/host_verify/child_contracts_tests.rs (new)
- loom/src/host_verify/run_fingerprint.rs
- loom/src/host_verify/run_fingerprint_tests.rs

Read-only for you: loom/src/host_verify/run_fingerprint/contract_tests.rs (frozen by the contract session; its `#[cfg(test)] mod contract_tests;` line is already in run_fingerprint.rs as derived scaffold: keep it, never edit the file).

You do not touch `host_verify/mod.rs` or any other file.

## Read-only context

- loom/src/verify/contracts/completion_report.rs after worker a-excerpt-core: `pub const OUTPUT_LABEL: &str`, `ContractVerdict { id, failures, marker, output }`, `pub fn failure_summary(&self) -> String` (re-exported as `crate::verify::contracts::completion::{ContractVerdict, ContractCheck, OUTPUT_LABEL}`). `failure_summary` returns `contract '<id>' passes` for a passing contract, else the failure lines, the confined-runner advice when a marker is set, and last the labelled fenced output.
- loom/src/host_verify/child_contracts.rs: `record_check` (about 100-125) and `outcome` (about 127-136, cuts the summary to `SUMMARY_MAX_BYTES` = 8 KiB).
- loom/src/host_verify/run_fingerprint.rs: `failing_fingerprint` (whole file, 41 lines at e15c51f46). Callers: `host_verify/churn.rs` (about 55 and 89) and `wait_report.rs` (about 253).
- Test pattern: loom/src/host_verify/tests_goal_gaps.rs (`Progress::new(&fx.work_dir, STAGE, OLD_JOB)`, `progress.take_outcomes()`, `fixture()` from `tests_wait`).

## What to build

1. `record_check` in child_contracts.rs: the per-contract loop body becomes

   ```rust
   for contract in &check.contracts {
       let label = format!("contract:{}", contract.id);
       let summary = contract_summary(contract);
       progress.record(outcome(&label, contract.failures.is_empty(), &summary), None);
   }
   ```

   The drift outcome above it stays. Remove the hand-built `summary` and `marker` text from the loop (it now lives in `failure_summary`, unchanged). Extend the doc comment of `record_check` with one sentence: a failing contract's summary ends with the labelled output block of its run.

   The block must never be cut open. `outcome` cuts every summary to `SUMMARY_MAX_BYTES` (8 KiB) with `truncate_to_byte_limit`, which keeps the head: failure lines long enough (a long command, several collection problems, the confined-runner advice) push the cut inside the fence, and the stored text then holds an unclosed fence followed by nothing. Build the summary through a private `fn contract_summary(contract: &ContractVerdict) -> String`: `contract.failure_summary()`; when that is longer than `SUMMARY_MAX_BYTES`, the summary of the same verdict without its output (`ContractVerdict { output: None, ..contract.clone() }.failure_summary()`, `ContractVerdict` is `Clone`), so the block is dropped whole and the failure lines keep the space. The loop calls `contract_summary(contract)`; the wiring check still finds `failure_summary(` in this file.
2. Declare the new test file at the end of child_contracts.rs: `#[cfg(test)] #[path = "child_contracts_tests.rs"] mod tests;` (the pattern of `completion.rs` in loom/src/verify/contracts).
3. `run_fingerprint.rs`: add

   ```rust
   use crate::verify::contracts::completion::OUTPUT_LABEL;

   /// The part of a failed outcome's summary the fingerprint hashes: the text before the
   /// quoted output of a failing contract's run (the output label), which carries per-run
   /// values such as thread ids, temp paths and ports.
   fn hashed_part(summary: &str) -> &str {
       summary.split(OUTPUT_LABEL).next().unwrap_or(summary)
   }
   ```

   and hash `hashed_part(&outcome.summary)` where the loop hashes `&outcome.summary` at the stage base (the `DURATION` replacement stays). Leave the pipeline-error branch as it is.
4. Tests:
   - run_fingerprint_tests.rs: `the_contract_output_block_is_not_hashed` (two failed `contract:a` outcomes whose summaries share the failure line and differ only after `OUTPUT_LABEL` give equal fingerprints) and `a_different_failure_line_changes_the_fingerprint` (copy the `outcome(label, passed, summary)` helper already in the file).
   - child_contracts_tests.rs: `an_oversized_summary_drops_the_output_block_whole` (a failing verdict whose `failures` hold 6 KiB of lines and whose `output` is a 3,000-byte excerpt holding a backtick run; the recorded summary does not contain `OUTPUT_LABEL`, holds every failure line, and is at most 8 KiB; a verdict with one short failure line and the same output keeps the label and a fence that closes, that is, the last line of the summary is the fence that opened the block), and `a_failing_contract_records_its_output_block` (a `ContractCheck` with one passing verdict `a` and one failing verdict `b` whose `output` is `Some("boom line\n")`, plus a drift line; `record_check` into a `Progress`; the outcomes are `frozen-files` (the `FROZEN_FILES_LABEL` constant of `crate::verify::completion`), `contract:a` with the summary `contract 'a' passes`, and `contract:b` failed with a summary that holds `OUTPUT_LABEL` and `boom line`) and `a_huge_output_is_cut_to_the_summary_limit` (a verdict whose `output` is 20 KiB: the recorded summary is at most 8 KiB).

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib host_verify::run_fingerprint
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_contracts
rustfmt --edition 2021 --check loom/src/host_verify/child_contracts.rs loom/src/host_verify/child_contracts_tests.rs loom/src/host_verify/run_fingerprint.rs loom/src/host_verify/run_fingerprint_tests.rs
```

## Traps

- If `cargo check` fails only because `failure_summary` or `OUTPUT_LABEL` is missing, worker a-excerpt-core has not finished: stop and report that. If the test profile fails in a file you do not own, report the file and the first error and stop.
- The frozen contract file loom/src/host_verify/run_fingerprint/contract_tests.rs calls `failing_fingerprint` with outcomes whose summaries differ after the label; do not change its signature.
- Keep `child_contracts.rs` under 400 lines (it is 330 lines at e15c51f46) and every function under 50 lines.
- A rustdoc link to a private item fails `cargo doc -D warnings`: use code spans in doc comments.
- Do not edit `wait_report.rs` or `churn.rs`: both call `failing_fingerprint` unchanged.

## Report

Files changed; every command above and its result; anything left undone.
