# Brief: cache-names

Stage `small-live-bugs` of `doc/plans/PLAN-loom-priority-fixes.md` (section "Stage: small-live-bugs", design S1, bug #15). Two other workers run beside you in other files (the shell hook and two prompt files); you share no file with them.

A certified pass-cache hit must vouch for exactly the files a fresh run of the same command would. `loom/src/verify/impact_tests/runs.rs::judge_cached` returns `Run::Passed { passed: None, .. }` for a hit, so `Selection::vouched` (`loom/src/verify/impact_tests/report.rs`) matches no file. Fix: the cached record keeps the passed test names the adapter read; the hit returns them. The names come from `TestRunnerAdapter::passed_tests` (`loom/src/testrun/mod.rs`, one argument `&RunOutput`), already implemented for cargo-test; do not touch any adapter.

## Rules you must follow (you read no CLAUDE.md and no skill)

- Never run git, never touch `.loom/`, `.claude/` or `.git/`. Edit only the files listed below.
- No stubs, placeholders, `todo!()`, `unimplemented!()` or commented-out code. Production file under 400 lines, function under 50 lines. `runs.rs` is 380 lines now: add nothing beyond the one-line change.
- Every `///` line you add must pass `RUSTDOCFLAGS="-D warnings" cargo doc`: an intra-doc link to a private item fails it, so put identifiers in backticks without brackets unless the item is public.
- Comments say a non-obvious constraint in plain declarative prose. No emoji, no mention of any AI, no words like robust, seamless, leverage.
- Leave 10% margin under size limits: `cargo fmt` can push a file over.
- No backwards-compatibility or migration code: a changed cache record version simply stops matching old records.

## Files you own (write)

- `loom/src/verify/criteria/cache_contract.rs`
- `loom/src/verify/criteria/zero_tests.rs`
- `loom/src/verify/criteria/criterion_eval.rs`
- `loom/src/verify/criteria/result.rs`
- `loom/src/verify/criteria/probe.rs`
- `loom/src/verify/criteria/runner.rs`
- `loom/src/verify/impact_tests/runs.rs` (the `judge_cached` function only)
- `loom/src/verify/impact_tests/runs_tests.rs`
- `loom/src/verify/impact_tests_tests.rs`
- `loom/src/verify/contracts/completion_tests.rs`
- `loom/src/verify/criteria/tests/cache_contract_tests.rs`

## Read-only

- Frozen contract files written by the contract session, which you never edit: `loom/src/verify/impact_tests/runs_contract_tests.rs` and `loom/src/verify/criteria/tests/cache_names_contract_tests.rs` (they may not exist yet when you start; their `mod` lines are added to `runs.rs` and `loom/src/verify/criteria/tests/mod.rs` by loom, leave them alone). Read them first when present: they fix the observable behaviour.
- `loom/src/verify/criteria/cache.rs` (`store_pass` returns `Ok(false)` and stores nothing when the serialized record passes `MAX_CACHE_RECORD_BYTES`, 32 KiB), `loom/src/verify/impact_tests/report.rs`, `loom/src/verify/contracts/completion.rs` (its own `judge_cached` reads only `tests_executed`; leave it), `loom/src/testrun/**`.

## Interfaces pinned

- `cache_contract.rs`: `AssertionVerdict` gains `pub(super) passed_tests: Option<Vec<String>>` with a `///` line; `CriterionContract::verdict` sets it `None`; `pub(super) const CACHE_RECORD_VERSION: u32 = 6;` (it is 5 now); `pub(super) const MAX_PASSED_NAMES_BYTES: usize = 12 * 1024;`; `pub(super) fn bounded_names(names: Vec<String>) -> Option<Vec<String>>` returns `Some(names)` while the sum of `name.len() + 12` over all names is at most `MAX_PASSED_NAMES_BYTES`, else `None`. `verdict_with_tests` keeps its signature.
- `zero_tests.rs`: `pub(super) fn passed_names(command: &str, cwd: &Path, result: &CriterionResult) -> Option<Vec<String>>`: `registry::recognize(command, cwd)?`, build the same `RunOutput { stdout, stderr, exit_code }` that `recognized_summary` builds, `adapter.passed_tests(&output)`, then `bounded_names`. Reuse `recognized_summary`'s lookup shape; do not re-parse a summary.
- `criterion_eval.rs::evaluate`: under the existing condition `contract.guards_zero_tests() && !result.timed_out`, also compute `passed_names(command.expanded, command.cwd, result)` and assign it to `verdict.passed_tests` after `verdict_with_tests` returns (make `verdict` mutable). Outside the condition it stays `None`.
- `result.rs`: `pub cached_passed_tests: Option<Vec<String>>` on `CriterionResult` (doc line like `cached_tests_executed`; `None` in `new`); `cached_verdict(command, exit_code, stdout, stderr, tests_executed, passed_tests: Option<Vec<String>>, duration)` sets it.
- `runner.rs::cached_outcome`: pass `record.verdict.passed_tests`.
- `probe.rs`: `CachedRun` gains `pub(in crate::verify) passed: Option<Vec<String>>` (doc: the names the original run passed); the constructor in `CriteriaProbe::run` sets `passed: run.cached_passed_tests.clone()`.
- `runs.rs::judge_cached`: the `(Some(_), Some(0))` arm returns `passed: cached.passed.clone()`; the `(None, Some(0))` arm stays `passed: None`; the `(Some(0), _)` arm unchanged.

## Steps

1. `cache_contract.rs`, `zero_tests.rs`, `criterion_eval.rs`, `result.rs`, `runner.rs`, `probe.rs`, `runs.rs` as pinned. Acceptance: `cargo check --manifest-path loom/Cargo.toml --lib` compiles.
2. Literal `CachedRun { tests_executed ... }` constructions gain `passed: None`: `runs_tests.rs` (`cached_zero_test_tail` uses shorthand `CachedRun { tests_executed }`, and `incomplete_capture_is_inconclusive_even_with_a_pass_or_cached_count`), `impact_tests_tests.rs` (`Output::run`), `contracts/completion_tests.rs` (`CachedTail::run`). Acceptance: `cargo check --manifest-path loom/Cargo.toml --tests` compiles.
3. New tests, each small: in `runs_tests.rs`, a cached `ProbeRun` whose `CachedRun` has `tests_executed: Some(2)` and `passed: Some(vec!["a::t1","a::t2"])` yields `Run::Passed` carrying exactly those two names, and one with `passed: None` still yields `passed: None`; in `cache_contract_tests.rs`, a verdict with `passed_tests: Some(names)` stored by `CachedCriterionPass::from_result` serializes and deserializes with the names intact, and `bounded_names` returns `None` for 4,200 names of 40 bytes and `Some` for 100.
4. The existing test `a_cached_pass_is_judged_by_its_recorded_count` keeps asserting `passed: None` for a record with no names: leave its assertion.

## Traps

- Names must come from the output of the command the cache certified, at the moment it ran (`evaluate`), never from a later parse of the stored tails. A hit whose adapter named nothing keeps `None`; never invent names from `tests_executed`.
- The cap is a byte budget, not a count: 4,096 names of 40 bytes are about 160 KiB and `store_pass` would silently drop the whole entry.
- `CriterionResult { ..result.clone() }` literals elsewhere (`commands/plan/verify/dry_run_tail.rs`) use struct update and need no edit.
- Several cargo test filters go after one `--`.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --tests
cargo test --manifest-path loom/Cargo.toml --lib -- verify::criteria:: verify::impact_tests:: verify::contracts::completion::
rustfmt --edition 2021 loom/src/verify/criteria/cache_contract.rs loom/src/verify/criteria/zero_tests.rs loom/src/verify/criteria/criterion_eval.rs loom/src/verify/criteria/result.rs loom/src/verify/criteria/probe.rs loom/src/verify/criteria/runner.rs loom/src/verify/impact_tests/runs.rs loom/src/verify/impact_tests/runs_tests.rs loom/src/verify/impact_tests_tests.rs loom/src/verify/contracts/completion_tests.rs loom/src/verify/criteria/tests/cache_contract_tests.rs
```

As a Codex worker you may run only the compile check; the main agent runs the tests.

## Report

Files changed; the new `CACHE_RECORD_VERSION`; `runs.rs` line count; compile result; surprises; anything unresolved.
