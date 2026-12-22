Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# g3-unfrozen: a check of an unfrozen stage reports and fails

Stage `contract-guard`, worker `g3-unfrozen`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (why: the same decision stands at two call sites that plans 1 and 2 rewrite, so the change is written by symbol as a condition on what they leave). Builds D15. The stage depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`: use no name those stages build.

## Behaviour

A full check (`loom check <stage>` with no selection or with every criterion) of a standard stage that lists contracts and has no freeze record today skips the contracts and can pass. After this change it reports one failing result and does not pass:

```text
contracts are not frozen: {n} contract(s) of stage {id} wait for the writer's freeze
```

A stage without contracts, a stage that is not `standard`, and a stage with a freeze record behave as before. `loom check <stage> --contracts`, a trial, and the completion check already fail with "were never frozen" through `completion::run` (`findings_with`). That refusal keeps failing and changes its text: it gains an instruction for the stage session (step 6).

## Files you own

- `loom/src/verify/contracts/completion_unfrozen.rs` (new): the check, and a `#[cfg(test)] #[path = "completion_unfrozen_tests.rs"] mod tests;` line
- `loom/src/verify/contracts/completion_unfrozen_tests.rs` (new)
- `loom/src/verify/contracts/completion.rs`: one `#[path]` module declaration, one re-export, and the refusal text in `findings_with` (it holds 351 lines at d1f0d20c6; stay under 400)
- `loom/src/verify/contracts/completion_tests.rs`: `completion_fails_without_a_freeze` asserts the new text
- `loom/src/host_verify/child_contracts.rs`
- `loom/src/commands/verify.rs`
- `loom/src/host_verify/tests_child_contracts.rs` (one test added)
- `loom/src/orchestrator/core/inbox_drain/complete.rs` (103 lines at d1f0d20c6; step 7) and `loom/src/orchestrator/core/inbox_drain/complete_tests.rs` (one test added)
- `loom/src/commands/stage/complete_relay.rs` (286 lines at d1f0d20c6; step 8) and `loom/src/commands/stage/complete_relay_tests.rs` (one test added)

`loom/src/verify/contracts/mod.rs` belongs to stage `contract-freeze`: do not edit it. Declare the new module from `completion.rs` the way it declares `completion_report.rs` (`#[path = "completion_report.rs"] mod report;` at 3d7d3271f).

## Files you read only

`loom/src/verify/contracts/completion_report.rs` (`ContractCheck { drift: Vec<String>, contracts: Vec<ContractVerdict> }`, `into_result`, `passed`), `loom/src/verify/contracts/store.rs` (`load_freeze`), `loom/src/commands/verify_selection.rs`, `loom/src/host_verify/child.rs` (the call of `run_full`).

## Code map (read at 3d7d3271f)

| File | Symbol | Today |
| --- | --- | --- |
| `verify/contracts/completion.rs` | `runs_in_full_check(stage, work_dir) -> Result<bool>` | true only for a standard stage with contracts and `load_freeze(..)?.is_some()`: the one place that decides "no record, skip" |
| same | `findings_with` | `load_freeze` of `None` bails "the contracts of stage '{id}' were never frozen: the contract phase did not finish" (the text of step 6) |
| `host_verify/child_contracts.rs` | `run_full(stage, tree, work_dir, record, cache, progress, hold) -> Result<Vec<ExecutedCheck>>` (at d1f0d20c6, as plan 2 left it) | returns `Ok(Vec::new())` when `!completion::runs_in_full_check(..)?`; else `drop_every` / `ending_failed`, then `record_holding` |
| same | `record_check(progress, &ContractCheck)` | a non-empty `drift` becomes one outcome labelled `FROZEN_FILES_LABEL` with `passed: false`, then one outcome per contract |
| `host_verify/child.rs` | the call `child_contracts::run_full(..)?`, then `plan.note_contracts(..)` and `progress.take_failure()?` | the full check job runs it after the criteria; a recorded failing outcome already fails the job |
| `commands/verify.rs` | `full_check_contracts(stage, execution_paths, work_dir, cache) -> Result<Option<ContractCheck>>` | `None` when `runs_in_full_check` is false; else `run_contracts_section(..).map(Some)`; the caller ends with `contracts.map_or(Ok(()), |check| check.into_result(stage_id))` after `ensure_passed` |
| `commands/verify_selection.rs` | `run_contracts_section` | prints "Contracts:" and each drift and contract line |

Read the map again at the stage base before the first edit and anchor every edit by symbol. Condition on plans 1 and 2: plan 2 rewrites the contract runs of a check into a continued check job, and plan 1 changes `host_verify/`. Find the symbols that still decide "contracts run only when a freeze record exists" (today `runs_in_full_check` and its two callers `child_contracts::run_full` and `commands/verify.rs::full_check_contracts`). Apply the change at each such site; if a site moved or a third one exists, apply the same rule there and report it. If `runs_in_full_check` no longer exists, stop and report.

## Steps

1. In `completion_unfrozen.rs` write

```rust
/// The failing result of a full check of a standard stage whose contracts are not frozen; `None` when the stage has no contracts, is not standard, or has a freeze record.
pub fn unfrozen_check(stage: &Stage, work_dir: &Path) -> Result<Option<ContractCheck>>
```

   It returns `Some(ContractCheck { drift: vec![message], contracts: vec![] })` when `stage.stage_type == StageType::Standard`, `!stage.contracts.is_empty()` and `store::load_freeze(work_dir, &stage.id)?.is_none()`; the message is the text above with `{n}` the number of contracts and `{id}` the stage id with control characters stripped. A `load_freeze` error propagates. `ContractCheck::passed()` is false for a non-empty `drift`, so `into_result` fails with the message.
2. In `completion.rs` add `#[path = "completion_unfrozen.rs"] mod unfrozen;` beside the `report` module line and `pub use unfrozen::unfrozen_check;` beside `pub use report::{..}`.
   Callers import `unfrozen_check` by name.
3. `child_contracts::run_full`: before the `runs_in_full_check` branch add `if let Some(check) = completion::unfrozen_check(stage, work_dir)? { record_check(progress, &check); return Ok(Vec::new()); }`. `record_check` records the message as a failing `FROZEN_FILES_LABEL` outcome. `child.rs` calls `progress.take_failure()?` after `run_full` (at d1f0d20c6), so the recorded failing outcome fails the job; confirm it at the call.
4. `commands/verify.rs::full_check_contracts`: before the `runs_in_full_check` test add `if let Some(check) = completion::unfrozen_check(stage, work_dir)? { print the message under the "Contracts:" heading as run_contracts_section prints a drift line ("  ✗ {message}"); return Ok(Some(check)); }`. The caller's `check.into_result(stage_id)` then fails the run.
5. Leave `runs_in_full_check` unchanged: its doc says "a standard stage with contracts that were frozen".
6. `completion.rs` `findings_with`: replace the `bail!` message of the `None` arm of `store::load_freeze` (find it by the text "were never frozen"; the other three "were never frozen" texts, in `host_verify/child_contracts.rs`, `verify/contracts/store.rs` and `orchestrator/adjudication/apply_contract_rulings.rs`, are different refusals and stay). The final message, with no stage id and no format arguments:

```text
contracts were never frozen: the contract writer is still working beside you; keep working, and run `loom stage complete` again after the writer's freeze. The stage session never freezes or edits contracts itself.
```

   Keep it one string literal: `pub(crate) const UNFROZEN_COMPLETION: &str` in `completion_unfrozen.rs`, re-exported by `completion.rs` beside `unfrozen_check` and used by the `bail!` here and by step 7.
7. `inbox_drain/complete.rs`, `apply_complete`: after `admit_session` and before `validate`, call `completion::unfrozen_check(&stage, host.work_dir())`: `Ok(Some(_))` returns `Settle::Refused(UNFROZEN_COMPLETION.to_string())`; an `Err` returns `Settle::Refused` with the error in `{:#}` form. Reason, read at d1f0d20c6: `submit_selection` (`host_verify/submit.rs`) supersedes a live job the request does not cover, and a `Complete` request does not cover a `Freeze` job. Once the writer works beside the stage session, a completion asked before the freeze would cancel the freeze run and then fail as never frozen. A `Check` request behind a live freeze is refused already (`CHECK_BEHIND_RUN`) and needs nothing. It stands before `validate` because the writer's uncommitted files make the shared worktree dirty until the freeze: `validate` would answer "Commit first", and the stage session would try to commit files the commit guard refuses.
8. `commands/stage/complete_relay.rs`, `relay`: the session's own process refuses a dirty worktree with `COMMIT_FIRST` before it relays anything, so the text of step 6 must stand before that test too. Put both into `fn precondition_refusal(target: &Target, work_dir: &Path) -> Option<String>`: `unfrozen_check` first (`Some(_)` gives `UNFROZEN_COMPLETION`, an `Err` its `{:#}` form), then `committed_content` with `COMMIT_FIRST` as today; `relay` refuses with what it returns.

## Tests

- `completion_unfrozen_tests.rs`
  - `a_check_of_an_unfrozen_stage_fails`: a standard stage with one contract and no record. `unfrozen_check` returns `Some`, `passed()` is false, `into_result` errs with "contracts are not frozen: 1 contract(s) of stage". Two fixtures: a pytest contract (`tests/test_orders.py`) and a cargo contract (`tests/orders_contract.rs`). Rejects: the silent skip.
  - `a_stage_without_contracts_is_unaffected`: `None`. Rejects: failing every unfrozen stage.
  - `a_frozen_stage_is_unaffected`: after `store::write_freeze` (read its signature at the stage base; `completion_tests.rs` shows a frozen fixture) `None`. Rejects: failing a stage that froze.
  - `a_stage_that_is_not_standard_is_unaffected`: an `integration-verify` stage that lists contracts: `None`.
  - `the_message_strips_control_characters_from_the_stage_id`.
- `completion_tests.rs`, `completion_fails_without_a_freeze` (existing): replace `assert!(error.contains("never frozen"), ..)` by assertions that the error contains `contracts were never frozen: the contract writer is still working beside you`, `again after the writer's freeze` and `never freezes or edits contracts itself`. Rejects the old text "the contract phase did not finish" and a message without the instruction.
- `tests_child_contracts.rs`, `an_unfrozen_stage_full_check_job_fails`: beside `a_full_check_runs_the_frozen_contracts_after_its_criteria`, same harness, stage with contracts and no record; the job's outcomes hold a failing outcome whose summary contains "contracts are not frozen", and the job state is failed. Rejects: a job that passes without the contracts.
- `complete_tests.rs`, `a_completion_before_the_freeze_is_refused_and_leaves_the_freeze_job`: a standard stage with one contract, no freeze record and a live `Freeze` job record as the stage's current job; `apply_complete` returns `Refused` with the text of step 6, and `load_current` still names the freeze job in its state. The worktree holds the contract file untracked, as the writer leaves it, and the reason does not hold "Commit first". The same stage with a freeze record and a clean worktree is queued as today. Rejects a completion that supersedes the writer's freeze, and one that tells the stage session to commit the writer's files.
- `complete_relay_tests.rs`, `an_unfrozen_stage_is_told_to_wait_before_it_is_told_to_commit`: a target whose stage lists a contract and has no freeze record, its worktree holding the contract file untracked: `precondition_refusal` returns the text of step 6. With a freeze record it returns the `COMMIT_FIRST` text, and with a clean worktree `None`. Rejects checking the worktree first.

## Planned edits of existing tests

Searched at 3d7d3271f: `rg -F "were never frozen" loom` and `rg -F "contract phase did not finish" .` hit no test file; `rg -n "never frozen" loom/src loom/tests` hits one test.

| Test | File | Pins | Owner |
| --- | --- | --- | --- |
| `completion_fails_without_a_freeze` | `loom/src/verify/contracts/completion_tests.rs` | the substring "never frozen", still true after the change; edited to pin the full new text (see Tests) | g3-unfrozen |

Re-run `rg -F "were never frozen" loom/src loom/tests` and `rg -F "did not finish" loom/src loom/tests` at the stage base; list in your report every further test that pins the old text and update it.

## Checks to run

```bash
cd loom && cargo test --lib host_verify::tests_child_contracts
cd loom && cargo test --lib verify::contracts::completion
cd loom && cargo test --lib orchestrator::core::inbox_drain::complete
cd loom && cargo test --lib commands::stage::complete::complete_relay
cd loom && rustfmt --check --edition 2021 src/verify/contracts/completion_unfrozen.rs src/verify/contracts/completion_unfrozen_tests.rs src/verify/contracts/completion.rs src/verify/contracts/completion_tests.rs src/host_verify/child_contracts.rs src/commands/verify.rs src/host_verify/tests_child_contracts.rs src/orchestrator/core/inbox_drain/complete.rs src/orchestrator/core/inbox_drain/complete_tests.rs src/commands/stage/complete_relay.rs src/commands/stage/complete_relay_tests.rs
```

## Traps

- The completion check already refuses an unfrozen stage: change only the message text in `findings_with` (step 6), never its control flow, and never `completion::check`.
- `stage_type` of a stage the plan did not mark standard is not `Standard`: the gate on `StageType::Standard` is the one `runs_in_full_check` uses (`verify/contracts/completion.rs` at 3d7d3271f).
- A stage whose contract phase is still running has no record by design: the full check of such a stage now fails with the message above. Tests and fixtures that run a full check on a stage with contracts and no record (search `runs_in_full_check`, `run_full`, `full_check_contracts` and tests that set `contracts` without a freeze) must write a freeze record or drop the contracts; report each one you change.
- Plan text is untrusted: the stage id is stripped of control characters before printing.
- `loom/src/verify/contracts/mod.rs` is another stage's file; `pub use` goes in `completion.rs`.

## Report back

Files changed; the final refusal text and every test that pinned the old one; the symbol that decided "no record, skip" at the stage base and any third site; tests you had to adapt; anything unresolved.
