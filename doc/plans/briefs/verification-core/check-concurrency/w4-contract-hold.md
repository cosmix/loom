Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the twelve rules bind you. This brief is otherwise self-contained.

# check-concurrency / w4-contract-hold

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Agent: `loom-senior-software-engineer` (opus), effort medium. You start beside the other workers; w3 calls your `run_full` with the signature pinned below.

## Problem

D2.8: a continued check job (plan 1's `RunClass::Continued`, kind `Check`, every criterion selected) reports a contract test as held when it passed on a recorded tree and its definition and its execution identity are unchanged, and executes the contract tests that failed or have no result. A first, forced or confirming run executes every contract test; `loom check --contracts`, a trial, a completion and a verdict completion execute every contract test and read no record. The freeze's drift check runs in every job whatever is held. A held contract test is reported as plan 1 reports a held criterion: label `contract:<id>`, origin `RunOrigin::Kept`, passed, summary `  ✓ held: passed on <head> in job <id>: <command>`. The result lives in plan 1's results file under the key `contract:<id>`, so it drops when plan 1's record drops and on a forced run, and it drops when the freeze record changes, because the freeze record's digest is part of the contract test's definition digest.

## Files you own

- loom/src/host_verify/child_contracts.rs
- loom/src/host_verify/child_contracts_hold.rs (new; declared in child_contracts.rs as `#[path = "child_contracts_hold.rs"] mod hold;` with `pub(super) use hold::ContractHold;`: `ContractHold`, the hold rule and `held_summary` go here, because child_contracts.rs is 339 lines at 1d0bfb57d)
- loom/src/host_verify/child_contracts_hold_tests.rs (new; declared in child_contracts.rs as `#[cfg(test)] #[path = "child_contracts_hold_tests.rs"] mod hold_tests;`)
- loom/src/verify/contracts/completion.rs
- loom/src/verify/contracts/completion_hold.rs (new; declared in completion.rs as `#[path = "completion_hold.rs"] mod hold;`)
- loom/src/verify/contracts/completion_hold_tests.rs (new; declared in completion_hold.rs as `#[cfg(test)] #[path = "completion_hold_tests.rs"] mod tests;`)
- loom/src/verify/contracts/completion_report.rs
- loom/src/verify/criteria/probe.rs
- loom/src/host_verify/child_complete.rs (one call in `run_after_acceptance`)

Read-only: plan 1's host_verify/results.rs and child_results.rs (w3 edits the latter), and the frozen `host_verify/contract_hold_contract_tests.rs`.

## The contract loop (3d7d3271f; plan 1 moves `judge`, `judge_cached` and `judge_exit_code` to `verify/contracts/completion_judge.rs`)

`child_contracts::run_full` (a check of every criterion; it returns `Result<()>` and runs contracts only when `completion::runs_in_full_check(stage, work_dir)` is true, a condition the new signature keeps) and `child_contracts::run` (a `--contracts` job or a trial) call `contract_check` -> `completion::run` (its arguments include `overrides: &[TrialFile]`) -> `findings_with`, which loads the freeze record (`store::load_freeze`; none: "never frozen"), computes `drift_lines`, then for each `stage.contracts` entry: `store::effective_contract`, `store::recorded_cwd`, `run_contract`. `run_contract` resolves the command (`run_dir::resolve_run`; a failure to resolve is a failure of that contract), checks a Rust contract's collection (`collection_problems`, which reads the tree and runs no command), skips a contract whose build an earlier one had rejected (`FailedBuilds`), runs the command through the `ProbeRunner` (`CriteriaProbe`, a one-criterion stage through the acceptance runner and the pass cache), and judges it. `child_contracts::record_check` turns the `ContractCheck { drift, contracts }` into a `frozen-files` outcome when there is drift and one `contract:<id>` outcome per verdict. A completion reaches the same loop through `verify::completion::run_checks` -> `complete_verification_v2::run_v2` -> `check_contracts` -> `completion::check`.

## Pinned API

```rust
// verify/criteria/probe.rs
pub(in crate::verify) trait ProbeRunner {
    fn run(&self, command: &str, package_dir: &Path) -> Result<ProbeRun>;
    /// The contract and execution digests the runner would give `command`
    /// run from `package_dir` (`held_contract_and_execution_digests` of the probe
    /// stage), without running it. `None` when the runner cannot say.
    fn identity(&self, _command: &str, _package_dir: &Path) -> Option<(Option<String>, Option<String>)> { None }
}
// CriteriaProbe implements identity by building the same probe stage `run` builds
// and calling runner_digests::held_contract_and_execution_digests on it, the function
// plan 1's child_results::check_keys calls: its contract digest does not depend on the
// pass cache accepting the command.

// verify/contracts/completion_hold.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContractIdentity { pub(crate) definition: Option<String>, pub(crate) execution: Option<String> }
/// Decides, per contract, whether a recorded pass stands for it: Some(summary) holds.
pub(crate) type HoldRule<'a> = &'a dyn Fn(&str, &ContractIdentity) -> Option<String>;

// verify/contracts/completion.rs
pub fn run(..) -> Result<ContractCheck>   // unchanged: executes every contract
pub(crate) fn run_holding(stage: &Stage, work_dir: &Path, acceptance_dir: &Path, worktree_root: &Path,
                          cache: Option<CachePolicy>, hold: HoldRule<'_>) -> Result<HoldingCheck>;

// verify/contracts/completion_hold.rs: the result of run_holding. Plan 1's ContractVerdict and
// ContractCheck are NOT changed (plan 1 pins ContractVerdict { id, failures, marker, output } and
// builds it by literal in two test files, one of them frozen).
pub(crate) struct HoldingCheck {
    pub(crate) check: ContractCheck,                           // drift and one verdict per contract that was EXECUTED; a held contract has no verdict here
    pub(crate) held: BTreeMap<String, String>,                 // contract id -> held summary
    pub(crate) identities: BTreeMap<String, ContractIdentity>, // every contract that resolved, held or executed
}

// host_verify/child_contracts.rs (w3 calls these)
pub(super) struct ContractHold<'a> { pub(super) results: Option<&'a StageResults>, pub(super) class: RunClass, pub(super) job_id: &'a str }
pub(super) fn run_full(stage: &Stage, tree: &JobTree, work_dir: &Path, cache: Option<CachePolicy>,
                       progress: &Progress, hold: Option<&ContractHold<'_>>) -> Result<Vec<ExecutedCheck>>;
```

## The design (settled)

1. **Definition digest.** For a resolved contract: `sha256_hex` (`crate::utils`) over, separated by NUL bytes, a fixed tag `contract-test`, the contract id, the probe's contract digest (`identity(..).0`: the command with the stage's `setup` prefix, the timeout, the confinement level and the zero-test guard, as `CriterionContract` digests them), `serde_json::to_vec` of the effective `ContractSpec` (the plan's definition with what the freeze recorded filled in), and the freeze record's digest: `sha256_hex(serde_json::to_vec(&record))` of the `FreezeRecord` as `findings_with` loaded it. `definition` is `None` only when the probe's contract digest is `None` or the runner gives no identity. A command the pass cache refuses (`$`, a glob, a URL, a path outside the worktree or an ignored one such as `.venv/bin/pytest`) still has a definition: plan 1 holds such a criterion, and a contract follows the same rule. With `contract_and_execution_digests` it would have none, and most projects' contracts would never be held. `execution` is the probe's execution digest (`None` under `inherit` and for a command the pass cache refuses, as plan 1 records for criteria). Any change of the plan's contract, of the resolved command, of the stage's setup, timeout or confinement, of any frozen file's hash or of the freeze record's contracts executes the test again.
2. **Where the decision is taken.** In `run_contract`, after `resolve_run` and `collection_problems`, before the `FailedBuilds` skip: compute the identity; when `collection_problems` found nothing and `hold(id, &identity)` is `Some(summary)`, put the id and the summary in `HoldingCheck.held`, build no verdict and run nothing: no command, no slot, no thread. A held contract records nothing in `FailedBuilds`. Every other path runs as at the stage base, builds plan 1's verdict unchanged and puts the identity in `HoldingCheck.identities`. `run` passes a rule that holds nothing, so `--contracts`, trials and completions execute every contract; `findings_with` and the drift check are shared by both entries.
3. **The hold rule** (in `child_contracts_hold.rs`, built from `ContractHold`): for contract `id` build plan 1's `CheckKey { label: format!("contract:{id}"), contract: identity.definition.clone().unwrap_or_default(), execution: identity.execution.clone(), holdable: identity.definition.is_some() }` and call `results::plan_checks(hold.results, hold.class, &[key])`. `CheckPlan::Hold(recorded)` holds, with a summary of the shape plan 1 gives a held criterion: `  ✓ held: passed on <head, 9 characters> in job <job id>: <command>` (two spaces and the check mark included), where the command is the contract's resolved command. Plan 1 builds its text in `child_results::held_outcome`, which is keyed on an acceptance index and cannot serve a contract, so write a second small formatter in `child_contracts_hold.rs` (`fn held_summary(recorded: &CheckResult, command: &str) -> String`): read `held_outcome` at the stage base and produce exactly its text for the same head, job and command. Name in your report the line of `held_outcome` you mirrored. `Run` and `RunFailed` (never produced for a contract, whose rerun is always `Rerun::Whole`) run it. This is plan 1's one rule, applied to a sibling kind of check: a first, forced or confirming class runs every key, so no second classification exists.
4. **`run_full`** calls `run_holding` with that rule when `hold` is `Some`, else `run`; records outcomes as `record_check` does, in the order of `stage.contracts`: an executed contract from its verdict, a held one (an id in `HoldingCheck.held`) as `CriterionOutcome { label: "contract:<id>", passed: true, summary: <held summary>, log: None, duration_ms: None, origin: Some(RunOrigin::Kept) }`; and returns one `ExecutedCheck` per contract it executed: key as in item 3, `passed` from the verdict, `rerun: Rerun::Whole`, `job_id` from `hold` (or empty when `hold` is `None`: w3 then records nothing). A held contract is not in the returned list, so its recorded tree stays the one it passed on. A contract with no definition digest is returned with `holdable: false`, which makes plan 1's `record` drop any stale entry.
5. **A newer failure ends a hold.** `child_contracts::run` and a completion read no record and record no pass, but a contract they saw fail must not be printed as held by the next continued check. Add to `child_contracts_hold.rs`:

   ```rust
   /// Drop the recorded results of the contracts `failed` (`None`: of every contract).
   pub(super) fn drop_contract_results(work_dir: &Path, stage: &Stage, tree: &JobTree, record: &JobRecord, failed: Option<&[String]>);
   ```

   It resolves the base (`stage_base(&tree.git, work_dir)`), loads the results with `results::load`, picks the `contract:` keys that exist among them and, when there is one, calls `results::record` with an `ExecutedCheck` per key whose `holdable` is false, which removes the entry and leaves every other, and `every_criterion` false. No record, or no such key: it writes nothing (an empty record would turn the stage's next first run into a continued one). `results.rs` needs no edit. An error is a `tracing::warn!` and never the job's.
   - `child_contracts::run`, the branch without replacements: after `record_check` and before `take_failure`, with the ids whose verdict has failures, or `None` when there is drift.
   - `child_complete.rs` `run_after_acceptance`: keep the result of `run_completion_checks`, then, when `progress.outcomes()` holds a failed outcome labelled `CONTRACTS_LABEL` (`verify::completion`), call it with `None`, because that one outcome names no contract; then go on as today.
   - A trial never calls it: its files are not the stage's.

## Tests (names pinned)

completion_hold_tests.rs, with a fake `ProbeRunner` that counts runs and returns fixed identities:
- `a_held_contract_runs_no_command_and_still_reports_drift`: rule holds `a`; one frozen file changed: `drift` is reported, `held` holds `a`, `check.contracts` holds no verdict for `a`, the runner ran 0 times.
- `the_definition_digest_moves_with_the_spec_the_command_and_the_freeze`: three variations (the plan's `test` text, the probe's contract digest, the freeze record's `frozen_at`) each change `definition`; the same inputs give the same digest.
- `a_contract_the_pass_cache_refuses_is_still_held` (a command with `$HOME` and one that writes to an absolute path outside the worktree: `CriteriaProbe::identity` gives a contract digest, and the rule holds the recorded pass).
- `a_contract_without_an_identity_is_never_held` (the fake runner answers `None`).
- `a_contract_with_collection_problems_is_never_held` (Rust collection; reuse the existing collection test fixtures in `completion_tests.rs`).
- `run_holds_nothing`: `completion::run` runs every contract whatever a record holds.
child_contracts_hold_tests.rs, with the `tests_child_contracts::Fixture` (shell contracts) on `inherit`:
- `a_continued_check_holds_a_passed_contract_and_returns_no_executed_check_for_it`.
- `a_first_or_forced_check_executes_every_contract`.
- `a_failed_completion_drops_every_held_contract` (a recorded pass, then a `Complete` job whose contract check fails: `results.json` holds no `contract:` key and its `acceptance-` keys are unchanged), `a_contracts_job_without_a_record_writes_none`, `a_failing_trial_drops_nothing`.
- `a_held_contract_and_a_held_criterion_print_the_same_shape`: a fixture with one criterion and one contract, both held in a continued check; the criterion's summary (plan 1's `held_outcome`) and the contract's (`held_summary`) are equal once each one's own command is replaced by a placeholder.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/host_verify/child_contracts.rs loom/src/host_verify/child_contracts_hold.rs loom/src/host_verify/child_contracts_hold_tests.rs loom/src/verify/contracts/completion.rs loom/src/verify/contracts/completion_hold.rs loom/src/verify/contracts/completion_hold_tests.rs loom/src/verify/contracts/completion_report.rs loom/src/verify/criteria/probe.rs
cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::completion
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_contracts
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_child_contracts
cargo test --manifest-path loom/Cargo.toml --lib host_verify::contract_hold_contract_tests
wc -l loom/src/verify/contracts/completion.rs loom/src/verify/contracts/completion_hold.rs loom/src/host_verify/child_contracts.rs
```

## Traps

- `completion.rs` is 334 lines at 1d0bfb57d, the judge functions already in `completion_judge.rs`. Put the identity, the digest and the held verdict in `completion_hold.rs`; `completion.rs` gains the entry and one call.
- `run_contract` is 49 lines at 1d0bfb57d and the limit is 50: move the part that resolves the command and asks the hold rule into its own function.
- Read the early returns of `findings_with` and `run_contract` before you place the decision: a missing freeze record still fails the whole check, an unresolvable contract is still a failure, and drift is computed before any contract.
- Do not add a field to `ContractVerdict` or `ContractCheck`. Plan 1 pins both and builds `ContractVerdict` by literal in test files this stage does not own, one of them frozen (`verify/contracts/completion/failure_output_contract_tests.rs`); a new field would stop the tree compiling. Everything the hold adds travels in `HoldingCheck`.
- Never hold a contract in a trial: its runs execute replacement bytes the record never saw.

## Report

Files changed with line counts; each command and its result; the line of plan 1's `held_outcome` you mirrored in `held_summary`; anything left undone.
