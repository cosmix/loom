Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the rules bind you. This brief is otherwise self-contained.

# check-concurrency / w3-job

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You start beside the other workers and call three APIs pinned below: w1's `slots`, w4's `child_contracts::run_full` and `ContractHold`, and w5's `slot_wait`. The crate compiles once w1, w4, w5 and you have returned. Do not wait: finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Problem

Three things meet in the host child. Each job process enters its check-slot pool once, on the thread that runs `run_job`, before the job kind is dispatched, so every command of every kind (a check, a completion, a freeze, a test job) holds a slot through the executor and a command outside a host job holds none (D2.3, "every project command of a host job holds a slot"). The gate's acceptance runs its criteria at the same time. And a continued check job holds the contract tests that passed (D2.8): the run class comes from plan 1's one classification of the job and reaches the contract loop through you.

## Files you own

- loom/src/host_verify/child.rs
- loom/src/host_verify/child_results.rs (plan 1's)
- loom/src/host_verify/child_results_parallel.rs (new; the concurrent path of design point 3; declared in child_results.rs as `#[path = "child_results_parallel.rs"] mod parallel;`)
- loom/src/host_verify/child_results_tests.rs (plan 1's; you add tests)
- loom/src/host_verify/tests_child_concurrency.rs (new; declared in child.rs as `#[cfg(test)] #[path = "tests_child_concurrency.rs"] mod concurrency_tests;`)
- loom/src/host_verify/child_pool.rs (only as the first trap below says)
- loom/src/host_verify/child_rerun.rs (plan 1's, 157 lines; holds `run_by_name`; declared in child_results.rs as `#[path = "child_rerun.rs"] mod rerun;` and re-exported there. You change what `run_by_name` returns, nothing else)
- loom/src/host_verify/child_progress.rs (only for the one edit of "The line for an unproven parser")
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
3. **Narrowed reruns run beside the whole runs, in a standard stage.** For every other stage type `run_plans` keeps plan 1's loop: the whole runs, then each `RunFailed` index in criterion order, one that declines rerun whole at its own position. Every command there holds every slot, and threads that wait for that lock would run in whatever order it wakes them. The rest of this point is `StageType::Standard` alone, in `child_results_parallel.rs`. In plan 1's `child_results::run` the order is: record each `Hold`; run every `Run` index in one runner call; then each `RunFailed(names)` index through `run_by_name`, one after another, with a whole run of an index whose narrowing declines. Change only the order of execution: inside one `std::thread::scope`, start `min(<number of RunFailed indices>, slots::ceiling_now().unwrap_or(1))` threads with `slots::scoped`, which take the `RunFailed` indices in order from an `AtomicUsize` (each runs `run_by_name` and returns its judged result without recording it), run the `Run` call on the job thread, join the narrowed threads, then record their results through `progress` in index order; the indices that declined run afterwards in one runner call with `only` set to them. The recorded order does not depend on finishing order: held outcomes, then executed criteria in criterion order, then narrowed ones in criterion order, then the declined ones in criterion order. The last group is the one difference from plan 1, which records a declined rerun between two narrowed ones; every reader finds an outcome by its label. At 1d0bfb57d `run_by_name` (`child_rerun.rs`) records through `progress` itself, with `progress.acceptance_with_rerun(index, &result, &job.stage.setup, rerun)`. Take that call out: `run_by_name` loses its `progress` parameter and returns what it judged,

   ```rust
   // child_rerun.rs, re-exported by child_results.rs
   pub(in super::super) struct ByName { pub result: CriterionResult, pub rerun: Rerun, pub count: u32, pub note: Option<String> }
   pub(in super::super) fn run_by_name(job: &GateJob<'_>, index: usize, names: &[String]) -> Option<ByName>
   ```

   (`result`, `rerun` and `count` exactly as computed today, `rerun` being `Rerun::Whole` for a pass and what `narrowed_rerun` gives for a failure; `note` is `rerun_note(sole.adapter)`; `None` where it returns `None` today.) The caller records each `ByName` with `record_by_name` ("The line for an unproven parser") and sets `fact.by_name = Some(count)` and `fact.unproven = by_name.note.is_some()` (`CriterionFact.unproven`, the skeleton's field). `short_pass_job` in child_results_tests.rs calls `run_by_name` twice: drop the argument and compare `count`, keeping both assertions. The outcomes and `by_name` facts must equal what plan 1's sequential code records, the place of a declined one apart.
4. **Contract holds.** Plan 1 pins `GatePlan` (`pub(super)`, in `child_results.rs`) with at least `results: Option<StageResults>`, `class: RunClass`, `base: Option<String>` (`None` when the record is disabled for the job: a knowledge tree or an unreadable base), `tree_ref: TreeRef`, `keys: Vec<CheckKey>` and `plans: Vec<CheckPlan>`; read it at the stage base and stop if a name differs. Add to it: `fn contract_hold(&self) -> Option<ContractHold<'_>>`, `Some` only when the record is enabled for this job (not a knowledge tree, base readable: the cases where plan 1's `store` writes), carrying the loaded `StageResults`, the class `open` computed and the job id; and `fn note_contracts(&mut self, executed: Vec<ExecutedCheck>)`. `child.rs::run_check` passes `plan.contract_hold().as_ref()` to `child_contracts::run_full` and hands the returned checks to `note_contracts`; plan 1's `store` appends them to the acceptance checks it records, under the same conditions (tree unchanged, record enabled). No second classification: the class is the one `results::classify` gave this job in `open`. `run_full` runs only in a check of every criterion, so a `--criterion` selection, a `--contracts` job (`child_contracts::run`), an `at_base` job, a trial and every completion pass no hold and write no contract result. A completion executes every contract test (D2.8); its one edit, in `child_complete.rs`, is w4's.
5. Nothing else in the child changes. `child_complete.rs` reaches the gate's acceptance through `completion_config` and needs no edit of yours.

## Tests

tests_child_concurrency.rs, with plan 1's `tests_complete_support::Fixture` (`Fixture::new(StageType::Standard, 2)`; `stage.sandbox.command_confinement = Some(CommandConfinement::Inherit)` with `update_stage`; markers in a `TempDir` outside the worktree, because an untracked file in the worktree changes the tree digest), driving `child::run_job` on a `fx.record(JobKind::Check, JobState::Running)` record:
- `a_job_waits_for_a_slot_and_writes_its_wait`: the test holds every slot through `Pool::new(&fx.work_dir, Arc::new(|| 4))?.all()`; `run_job` runs on a thread; poll until `load_slot_wait` shows `waiting_since` set; release after at least 1 s; the job passes; the file then holds `waiting_since: None` and `waited_ms >= 1000`; the criterion's outcome `duration_ms` is under 1000.
- `an_integration_verify_job_holds_every_slot`: `Fixture::new(StageType::IntegrationVerify, 2)` with one criterion that writes `up` and waits for `go`; once `up` exists, `Pool::try_one` from the test is `None`; the test writes `go`; the job passes.
- `a_job_without_a_pool_root_fails_and_runs_nothing`: a state root whose `check-slots` entry is a regular file; the job's result carries the error and the criterion's marker was never written.
child_results_tests.rs:
- `outcomes_are_held_then_executed_then_narrowed_in_criterion_order` (plan 1's narrowing fixture, two failed test-runner criteria and one plain failed criterion on a continued run).
- `a_declined_rerun_is_recorded_after_the_narrowed_ones` (standard: three failed test-runner criteria, the first of which declines: labels in the order 1, 2, 0, each with its own result).
- `a_continued_integration_check_runs_in_criterion_order` (integration-verify, continued: one whole run, one rerun by name that declines, one that narrows, each command appending its index to a marker file outside the worktree: the file and the labels show the whole run, then the declined one's whole run, then the narrowed one, and no two commands overlap).
- `a_continued_check_passes_its_class_to_the_contract_loop`: `contract_hold()` is `Some` with `RunClass::Continued` after a recorded first job, `None` for a knowledge stage.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/host_verify/child.rs loom/src/host_verify/child_results.rs loom/src/host_verify/child_rerun.rs loom/src/host_verify/child_progress.rs loom/src/host_verify/child_results_tests.rs loom/src/host_verify/tests_child_concurrency.rs
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child
cargo test --manifest-path loom/Cargo.toml --lib host_verify::results_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::concurrency_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_child
wc -l loom/src/host_verify/child.rs loom/src/host_verify/child_results.rs
```

## Traps

- `child.rs` is 364 lines at 1d0bfb57d. Measure. The helper `enter_pool` and its closures fit in about 30 lines; if `child.rs` would pass 400, put `enter_pool` in a new `host_verify/child_pool.rs` (declared in child.rs with `#[path]`) and name it in your report.
- The guard from `enter_job_pool` and the observer guard are `!Send`; both stay on the job thread for the whole of `run_job`. Criterion threads receive both through `slots::scoped` (w2 does that in the runner; you do it for narrowed reruns).
- Outcomes are released in criterion order, so a criterion that ended while an earlier one still runs has a log and no outcome yet: `unfinished_logs` (`store/live_log.rs`) lists it and `wait_report.rs` prints it as running, and a job stopped at its deadline loses its result, which the next continued run executes again. This is a known limit of the ordered release (common.md, D2.3); change neither file for it.
- Plan 1's frozen `results_contract_tests.rs` appends lines from several criteria to one marker file and counts them. Concurrency changes the order of those lines and not their number. If one of its assertions compares the lines in order, stop and report it to the main agent: it is a planned edit of a frozen test, never yours to make.
- A held contract test records nothing new; `note_contracts` receives only what the contract loop executed.



## The line for an unproven parser

Eight adapters name failed tests from a parser written from documented output alone (the skeleton's `crate::testrun::UNPROVEN_FAILED_PARSERS`; `TestRunnerAdapter::failed_tests_proven()` is false for them). Such a parser can name the wrong tests while its count agrees: the narrowed rerun then passes on tests that never failed, and the check holds a pass it did not earn until a confirming run. The user reads which results rest on such a parser in the gate report, and the statistics count them.

Read at 30ecfcef1 and in plan 1's briefs; read each again at the stage base. `Progress` is in `child_progress.rs`: `acceptance(&self, index, result, setup)` builds the summary with `verify::criteria::output::format_criterion_result` and records it in one step; `record(&self, outcome, output)` is the entry below it. The report a user reads is printed by `host_verify/wait_report.rs`: `write_marks` prints one line per outcome, `<mark> <label>`, with ` (kept)` after a kept pass, and a PASSED outcome prints nothing else, so its summary is never shown; a FAILED acceptance outcome prints its summary's head, or only the summary's FIRST line when the report's budget is spent. Plan 1's gate-evidence moves `write_failure`, `write_output` and `acceptance_excerpt` to `wait_report/failure.rs` and leaves `write_marks` where it is.

- `pub(super) fn rerun_note(adapter: &dyn TestRunnerAdapter) -> Option<String>` in `child_results.rs` (named exactly so; a frozen contract calls it): `None` when `adapter.failed_tests_proven()`; else one line: the text of `crate::testrun::UNPROVEN_RERUN_MARK`, then `: <adapter name> names failed tests from its documented output only, so these may not be the tests that failed; loom check <stage-id> --rerun runs the whole command`, with `adapter.name()` in the place of the adapter name and the words `<stage-id>` as written. The line holds no count and nothing that changes between two runs of the same check: the run fingerprint hashes a failed summary's head, and two runs of one failure must hash alike.
- `pub(super) fn record_by_name(progress: &Progress, index: usize, result: &CriterionResult, setup: &[String], rerun: Rerun, note: Option<&str>)` in `child_results.rs`: the one place a narrowed run is recorded, passed or failed, called for each `ByName` in index order (design point 3). `rerun` holds the failed test names the next continued run narrows to; it must reach `Progress`, or that run reruns the whole command. With `note` `None` it calls `progress.acceptance_with_rerun(index, result, setup, rerun)`; with `Some`, `progress.acceptance_noted(index, result, setup, rerun, note)`. With `note` `Some`, the recorded outcome's summary keeps its FIRST line as `progress.acceptance` writes it (for a failure that is the line with the criterion and its command, which the report prints alone when its budget is spent and which the causes lookup skips) and has the note as its SECOND line; the rest follows unchanged. Add beside `acceptance_with_rerun` in `child_progress.rs` a sibling `pub(super) fn acceptance_noted(&self, index: usize, result: &CriterionResult, setup: &[String], rerun: Rerun, note: &str)` that stores `rerun` for a failed result exactly as `acceptance_with_rerun` does, builds the same summary, inserts the note after the first line and records through `record`. Share the body: move it into one private function that takes `note: Option<&str>` and let both call it; the signatures and behaviour of `acceptance` and `acceptance_with_rerun` stay. That is the only edit of `child_progress.rs`. The summary keeps its byte cap (`truncate_to_byte_limit` keeps the head, so the note survives).
- `wait_report.rs`, `write_marks`: after the ` (kept)` suffix, an outcome whose label has `unproven: true` in the job's run facts gets the suffix ` (rerun by name, unproven parser)`. The caller loads them with `results::load_run_facts(site.work_dir, site.stage_id, &record.id)` (absent or unreadable: no suffix, an unreadable file logged) and passes the set of labels as a new argument. The summary is never searched: a failure excerpt can quote the note and a long command can push it past the summary's cap. This is the one place a passed narrowed rerun shows the mark, and it shows it for a failed one whatever the report's budget. Change nothing else in the file. Declare `#[cfg(test)] mod marks_tests;` there and write `loom/src/host_verify/wait_report/marks_tests.rs`.
- Nothing else changes: `by_name` is set as plan 1 sets it, and the history line reads the same fact (`history::record_ended`, the skeleton's code). Known and accepted: the causes lookup of plan 1 builds its query from a failed summary without its first line, so the note's words enter that query.

Tests: in `child_results_tests.rs`, `a_proven_adapter_has_no_rerun_note` and `the_note_is_the_second_line_of_a_narrowed_outcome` (passed and failed; the first line equals the one `acceptance` writes), and `a_failed_rerun_by_name_keeps_its_names_for_the_next_run` (an unproven adapter's stub, as `short_pass_job` writes one, whose narrowed run fails again: after `run`, `progress.rerun(index)` names the test that failed again, and a next continued job's plan for that criterion is `RunFailed` with that name). In `wait_report/marks_tests.rs`, `a_marked_outcome_prints_its_suffix` (a passed outcome whose fact says unproven prints `✓ acceptance-0 (rerun by name, unproven parser)`; a failed one `✗ acceptance-0 (rerun by name, unproven parser)`; one whose fact says otherwise prints no suffix although its summary quotes the mark; one whose first summary line fills the cap still prints it; a kept pass keeps ` (kept)`).

## Report

Files changed with line counts; each command and its result; any plan-1 name you did not find; anything left undone.
