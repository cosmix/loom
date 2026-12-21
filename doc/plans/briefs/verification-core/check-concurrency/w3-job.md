Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the rules bind you. This brief is otherwise self-contained.

# check-concurrency / w3-job

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You start beside the other workers and call three APIs pinned below: w1's `slots`, w4's `child_contracts::run_full` and `ContractHold`, and w5's `slot_wait`. The crate compiles once w1, w4, w5 and you have returned. Do not wait: finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Problem

Three things meet in the host child. Each job process enters its check-slot pool once, on the thread that runs `run_job`, before the job kind is dispatched, so every command of every kind (a check, a completion, a freeze, a test job) holds a slot through the executor and a command outside a host job holds none (D2.3, "every project command of a host job holds a slot"). The gate's acceptance runs its criteria at the same time. And a continued check job holds the contract tests that passed (D2.8): the run class comes from plan 1's one classification of the job and reaches the contract loop through you.

## Files you own

- loom/src/host_verify/child.rs
- loom/src/host_verify/child_results.rs (plan 1's; if it would pass 400 lines, put the new code in loom/src/host_verify/child_results_parallel.rs, declared in child_results.rs as `#[path = "child_results_parallel.rs"] mod parallel;`, and name it in your report)
- loom/src/host_verify/child_results_parallel.rs (only as above)
- loom/src/host_verify/child_results_tests.rs (plan 1's; you add tests)
- loom/src/host_verify/tests_child_concurrency.rs (new; declared in child.rs as `#[cfg(test)] #[path = "tests_child_concurrency.rs"] mod concurrency_tests;`)
- loom/src/host_verify/child_pool.rs (only as the first trap below says)
- loom/src/host_verify/child_results_name.rs (plan 1 creates it only if `child_results.rs` would pass 360 lines; if it exists, `run_by_name` lives there and it is yours)
- loom/src/host_verify/child_progress.rs (only for the one addition of "The line for an unproven parser")
- loom/src/host_verify/wait_report.rs (only `write_marks` and one module line, same section)
- loom/src/host_verify/wait_report/marks_tests.rs (new)

Read-only: host_verify/mod.rs (w5 owns it), child_contracts.rs (w4), runner.rs and history.rs (w5), the frozen contract files `host_verify/concurrency_contract_tests.rs` and `host_verify/contract_hold_contract_tests.rs`, and plan 1's frozen `host_verify/results_contract_tests.rs`.

## Pinned APIs you call

```rust
// w1: crate::verify::criteria::slots
pub(crate) enum SlotMode { One, All }  // SlotMode::for_stage(StageType)
pub(crate) struct WaitState { pub(crate) waited: Duration, pub(crate) waiting_since: Option<DateTime<Utc>> }
pub(crate) struct Pool;               // Pool::new(state_root: &Path, ceiling: Arc<dyn Fn() -> usize + Send + Sync>) -> Result<Pool>
pub(crate) struct JobPool { pub(crate) pool: Pool, pub(crate) mode: SlotMode, pub(crate) on_wait: Arc<dyn Fn(WaitState) + Send + Sync> }
pub(crate) fn enter_job_pool(job: JobPool) -> JobPoolGuard;   // !Send guard
pub(crate) fn scoped<'scope, 'env, T: Send + 'scope>(scope: &'scope Scope<'scope, 'env>, f: impl FnOnce() -> T + Send + 'scope) -> ScopedJoinHandle<'scope, T>;

// w5: crate::host_verify::slot_wait
pub(crate) struct SlotWait { pub(crate) waited_ms: u64, pub(crate) waiting_since: Option<DateTime<Utc>> } // impl From<&WaitState>
pub(crate) fn save_slot_wait(work_dir: &Path, kind: JobKind, stage_id: &str, job_id: &str, wait: &SlotWait) -> Result<()>;
pub(crate) fn load_slot_wait(work_dir: &Path, kind: JobKind, stage_id: &str, job_id: &str) -> Result<Option<SlotWait>>;

// w4: crate::host_verify::child_contracts
pub(super) struct ContractHold<'a> {
    pub(super) results: Option<&'a StageResults>,   // plan 1's record as this job loaded it
    pub(super) class: RunClass,                     // plan 1's class of this job
    pub(super) job_id: &'a str,
}
pub(super) fn run_full(stage: &Stage, tree: &JobTree, work_dir: &Path, cache: Option<CachePolicy>,
                       progress: &Progress, hold: Option<&ContractHold<'_>>) -> Result<Vec<ExecutedCheck>>;

// the skeleton: the ceiling in force for a state root, read at every call
crate::user_config::ceilings::check_commands_in_force(work_dir: &Path) -> usize
```

## The design (settled)

1. **Enter the pool** in `child.rs::run_job`, after `load_running`, the watchdog and `record_groups` (the spawn observer), and before the `match record.kind`: a helper `fn enter_pool(work_dir: &Path, record: &JobRecord) -> Result<JobPoolGuard>` named exactly so (the stage's wiring check greps `enter_pool(`). The mode comes from one function beside it, `pub(super) fn slot_mode(work_dir: &Path, record: &JobRecord) -> SlotMode`, named exactly so (a frozen contract calls it): `SlotMode::All` for any job of an integration-verify stage (`SlotMode::for_stage` on the type `load_stage` gives), and for a job of kind `Test` whose request carries `exclusive: true` (`crate::host_verify::test_jobs::load_request(work_dir, &record.stage_id, &record.id)`, the skeleton's reader; the field is `TestRequest.exclusive`, which only a host-side caller sets); `SlotMode::One` otherwise, and when the stage or the request cannot be read (the job's own load then reports the error, as today). The ceiling closure captures the state root and calls `check_commands_in_force` at every call: D2.4, the ceiling is read by the job's own process at each slot attempt, project value over user value. The `on_wait` closure converts the state with `SlotWait::from` and calls `save_slot_wait(work_dir, record.kind, &record.stage_id, &record.id, ..)`; a failed write is a `tracing::warn!`, never a job error. When `Pool::new` fails, no command may run without a slot: the job ends with that error as its result's `error` (`finish(&record, Vec::new(), Err(error), None)`, saved as every result is), and its kind is not dispatched. The pool covers every arm, the skeleton's `JobKind::Test` arm included; stage `worker-tests` calls no slot function.
2. **Concurrent acceptance.** `acceptance_config` adds `.with_concurrent_criteria()` (w2's flag). The runner runs criteria at once only for a standard stage inside a job (w2), so a completion's acceptance runs at once too, and an integration-verify stage's runs one at a time holding every slot.
3. **Narrowed reruns run beside the whole runs.** In plan 1's `child_results::run` the order is: record each `Hold`; run every `Run` index in one runner call; then each `RunFailed(names)` index through `run_by_name`, one after another, with a whole run of an index whose narrowing declines. Change only the order of execution: inside one `std::thread::scope`, start one `slots::scoped` thread per `RunFailed` index (each runs `run_by_name` and returns its judged result without recording it), run the `Run` call on the job thread, join the narrowed threads, then record their results through `progress` in index order; the indices that declined run afterwards in one runner call with `only` set to them. The recorded order is plan 1's and does not depend on finishing order: held outcomes, then executed criteria in criterion order, then narrowed ones in criterion order. If `run_by_name` records through `progress` itself, split that recording out first; the outcomes and `by_name` facts must equal what plan 1's sequential code records.
4. **Contract holds.** Plan 1 pins `GatePlan` (`pub(super)`, in `child_results.rs`) with at least `results: Option<StageResults>`, `class: RunClass`, `base: Option<String>` (`None` when the record is disabled for the job: a knowledge tree or an unreadable base), `tree_ref: TreeRef`, `keys: Vec<CheckKey>` and `plans: Vec<CheckPlan>`; read it at the stage base and stop if a name differs. Add to it: `fn contract_hold(&self) -> Option<ContractHold<'_>>`, `Some` only when the record is enabled for this job (not a knowledge tree, base readable: the cases where plan 1's `store` writes), carrying the loaded `StageResults`, the class `open` computed and the job id; and `fn note_contracts(&mut self, executed: Vec<ExecutedCheck>)`. `child.rs::run_check` passes `plan.contract_hold().as_ref()` to `child_contracts::run_full` and hands the returned checks to `note_contracts`; plan 1's `store` appends them to the acceptance checks it records, under the same conditions (tree unchanged, record enabled). No second classification: the class is the one `results::classify` gave this job in `open`. `run_full` runs only in a check of every criterion, so a `--criterion` selection, a `--contracts` job (`child_contracts::run`), an `at_base` job, a trial and every completion pass no hold and write no contract result. A completion executes every contract test (D2.8): `child_complete.rs` is not changed.
5. Nothing else in the child changes. `child_complete.rs` reaches the gate's acceptance through `completion_config` and needs no edit.

## Tests

tests_child_concurrency.rs, with plan 1's `tests_complete_support::Fixture` (`Fixture::new(StageType::Standard, 2)`; `stage.sandbox.command_confinement = Some(CommandConfinement::Inherit)` with `update_stage`; markers in a `TempDir` outside the worktree, because an untracked file in the worktree changes the tree digest), driving `child::run_job` on a `fx.record(JobKind::Check, JobState::Running)` record:
- `a_job_waits_for_a_slot_and_writes_its_wait`: the test holds every slot through `Pool::new(&fx.work_dir, Arc::new(|| 4))?.all()`; `run_job` runs on a thread; poll until `load_slot_wait` shows `waiting_since` set; release after at least 1 s; the job passes; the file then holds `waiting_since: None` and `waited_ms >= 1000`; the criterion's outcome `duration_ms` is under 1000.
- `an_integration_verify_job_holds_every_slot`: `Fixture::new(StageType::IntegrationVerify, 2)` with one criterion that writes `up` and waits for `go`; once `up` exists, `Pool::try_one` from the test is `None`; the test writes `go`; the job passes.
- `a_job_without_a_pool_root_fails_and_runs_nothing`: a state root whose `check-slots` entry is a regular file; the job's result carries the error and the criterion's marker was never written.
child_results_tests.rs:
- `outcomes_are_held_then_executed_then_narrowed_in_criterion_order` (plan 1's narrowing fixture, two failed test-runner criteria and one plain failed criterion on a continued run).
- `a_continued_check_passes_its_class_to_the_contract_loop`: `contract_hold()` is `Some` with `RunClass::Continued` after a recorded first job, `None` for a knowledge stage.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/host_verify/child.rs loom/src/host_verify/child_results.rs loom/src/host_verify/child_results_tests.rs loom/src/host_verify/tests_child_concurrency.rs
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child
cargo test --manifest-path loom/Cargo.toml --lib host_verify::results_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::concurrency_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_child
wc -l loom/src/host_verify/child.rs loom/src/host_verify/child_results.rs
```

## Traps

- `child.rs` was 374 lines at 3d7d3271f; plan 1 moved code out of it. Measure. The helper `enter_pool` and its closures fit in about 30 lines; if `child.rs` would pass 400, put `enter_pool` in a new `host_verify/child_pool.rs` (declared in child.rs with `#[path]`) and name it in your report.
- The guard from `enter_job_pool` and the observer guard are `!Send`; both stay on the job thread for the whole of `run_job`. Criterion threads receive both through `slots::scoped` (w2 does that in the runner; you do it for narrowed reruns).
- Plan 1's frozen `results_contract_tests.rs` appends lines from several criteria to one marker file and counts them. Concurrency changes the order of those lines and not their number. If one of its assertions compares the lines in order, stop and report it to the main agent: it is a planned edit of a frozen test, never yours to make.
- A held contract test records nothing new; `note_contracts` receives only what the contract loop executed.



## The line for an unproven parser

Eight adapters name failed tests from a parser written from documented output alone (the skeleton's `crate::testrun::UNPROVEN_FAILED_PARSERS`; `TestRunnerAdapter::failed_tests_proven()` is false for them). Such a parser can name the wrong tests while its count agrees: the narrowed rerun then passes on tests that never failed, and the check holds a pass it did not earn until a confirming run. The user reads which results rest on such a parser in the gate report, and the statistics count them.

Read at 30ecfcef1 and in plan 1's briefs; read each again at the stage base. `Progress` is in `child_progress.rs`: `acceptance(&self, index, result, setup)` builds the summary with `verify::criteria::output::format_criterion_result` and records it in one step; `record(&self, outcome, output)` is the entry below it. The report a user reads is printed by `host_verify/wait_report.rs`: `write_marks` prints one line per outcome, `<mark> <label>`, with ` (kept)` after a kept pass, and a PASSED outcome prints nothing else, so its summary is never shown; a FAILED acceptance outcome prints its summary's head, or only the summary's FIRST line when the report's budget is spent. Plan 1's gate-evidence moves `write_failure`, `write_output` and `acceptance_excerpt` to `wait_report/failure.rs` and leaves `write_marks` where it is.

- `pub(super) fn rerun_note(adapter: &dyn TestRunnerAdapter) -> Option<String>` in `child_results.rs` (named exactly so; a frozen contract calls it): `None` when `adapter.failed_tests_proven()`; else one line: the text of `crate::testrun::UNPROVEN_RERUN_MARK`, then `: <adapter name> names failed tests from its documented output only, so these may not be the tests that failed; loom check <stage-id> --rerun runs the whole command`, with `adapter.name()` in the place of the adapter name and the words `<stage-id>` as written. The line holds no count and nothing that changes between two runs of the same check: the run fingerprint hashes a failed summary's head, and two runs of one failure must hash alike.
- `pub(super) fn record_by_name(progress: &Progress, index: usize, result: &CriterionResult, setup: <the type plan 1's progress.acceptance takes>, note: Option<&str>)`: the one place a narrowed run is recorded. Plan 1's `run_by_name` calls `progress.acceptance(index, &result, &stage.setup)` for a passed and for a failed narrowed run; route both through `record_by_name`, passing `rerun_note(sole.adapter).as_deref()`. With `note` `Some`, the recorded outcome's summary keeps its FIRST line as `progress.acceptance` writes it (for a failure that is the line with the criterion and its command, which the report prints alone when its budget is spent and which the causes lookup skips) and has the note as its SECOND line; the rest follows unchanged. Add beside `acceptance` in `child_progress.rs` a sibling `pub(super) fn acceptance_noted(&self, index, result, setup, note: &str)` that builds the same summary, inserts the note after the first line and records through `record`; keep `acceptance` as it is. That addition is the only edit of `child_progress.rs`. The summary keeps its byte cap (`truncate_to_byte_limit` keeps the head, so the note survives).
- `wait_report.rs`, `write_marks`: after the ` (kept)` suffix, an outcome whose summary contains `crate::testrun::UNPROVEN_RERUN_MARK` gets the suffix ` (rerun by name, unproven parser)`. This is the one place a passed narrowed rerun shows the mark, and it shows it for a failed one whatever the report's budget. Change nothing else in the file. Declare `#[cfg(test)] mod marks_tests;` there and write `loom/src/host_verify/wait_report/marks_tests.rs`.
- Nothing else changes: `by_name` is set as plan 1 sets it, and the history line finds the mark by itself (`history::record_ended`, the skeleton's code). Known and accepted: the causes lookup of plan 1 builds its query from a failed summary without its first line, so the note's words enter that query.

Tests: in `child_results_tests.rs`, `a_proven_adapter_has_no_rerun_note` and `the_note_is_the_second_line_of_a_narrowed_outcome` (passed and failed; the first line equals the one `acceptance` writes). In `wait_report/marks_tests.rs`, `a_marked_outcome_prints_its_suffix` (a passed outcome with the mark in its summary prints `✓ acceptance-0 (rerun by name, unproven parser)`; a failed one `✗ acceptance-0 (rerun by name, unproven parser)`; one without the mark prints no suffix; a kept pass keeps ` (kept)`).

## Report

Files changed with line counts; each command and its result; how `run_by_name` had to be split, if it did; any plan-1 name you did not find; anything left undone.
