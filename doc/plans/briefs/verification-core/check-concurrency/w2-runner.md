Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the twelve rules bind you. This brief is otherwise self-contained.

# check-concurrency / w2-runner

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Agent: `loom-senior-software-engineer` (opus), effort medium. You start beside w1 and compile against w1's pinned API (`crate::verify::criteria::slots`); until w1 returns, `cargo check` fails on those names only.

## Problem

D2.3: in a gate job of a standard stage the selected acceptance criteria run at the same time, each on its own thread, each holding one check slot while its command runs, and outcomes reach every reader in criterion order whatever order they finish in. In integration-verify criteria run one at a time. A criterion with `exclusive: true` holds every slot. Every other caller of the runner keeps running one criterion after another. At 3d7d3271f `runner.rs::run_acceptance_with_config` is a plain `for` loop: an `Err` from one criterion stops it through `?`, the observer is called "before the next one starts" (`config.rs`, field `observer`), and `CollectedResults` keeps push order (`runner_results.rs`).

## Files you own

- loom/src/verify/criteria/runner.rs
- loom/src/verify/criteria/runner_parallel.rs (new; declared in runner.rs as `#[path = "runner_parallel.rs"] mod parallel;`)
- loom/src/verify/criteria/runner_parallel_tests.rs (new; declared in runner_parallel.rs as `#[cfg(test)] #[path = "runner_parallel_tests.rs"] mod tests;`)
- loom/src/verify/criteria/runner_results.rs
- loom/src/verify/criteria/config.rs
- loom/src/verify/goal_backward/truths.rs

## Who calls the runner (3d7d3271f), and what each needs

- The gate's acceptance: `host_verify/child.rs::run_configured` with the config of `acceptance_config` (a check and, through `completion_config`, a completion). After plan 1 it is called from `host_verify/child_results.rs::run` with `only` set to the criteria plan 1 plans as `Run`; held criteria (`CheckPlan::Hold`) never reach the runner, so a held criterion takes no slot and no thread. w3 sets the flag below on that config.
- Probes: `probe.rs::CriteriaProbe::run` builds a one-criterion stage (contract tests, impact-selected tests). The format gate (`verify/contracts/format_gate.rs`) passes its own config. The operator's `commands/stage/acceptance_runner.rs` zips results with the selected indices, and `verify/completion/resolved.rs` enumerates them: both need `results()` in criterion order. None of these sets the flag, so each keeps today's loop. `host_verify/child_base.rs` (its own `base_config`) and `commands/plan/verify/dry_run_exec.rs` call the runner too and set no flag. `host_verify/child_rerun.rs::run_by_name` clones the job's config and selects one criterion, so one call runs one command; w3 starts several calls at once in a standard stage.
- `run_acceptance_with_config` is `pub` and its signature stays.

## The pinned design

1. **The flag.** `CriteriaConfig` gains `pub concurrent_criteria: bool` (default `false`) and `pub fn with_concurrent_criteria(mut self) -> Self`. Rewrite the `observer` doc to: told each criterion's index and result in criterion order; with concurrent criteria, once every earlier selected criterion has finished.
2. **When criteria run at once** (`runner_parallel.rs::runs_concurrently(stage, config, selected) -> bool`): `config.concurrent_criteria && stage.stage_type == StageType::Standard && selected.len() > 1 && slots::in_job()`. The last term keeps a config built outside a host job from starting every criterion of a stage at once with no ceiling over them. Every other case runs today's loop.
3. **Exclusive.** One function both paths use: `fn run_one(...) -> Result<EvaluatedCriterion>` runs `prepare` and `run_criterion` and, when the criterion is `AcceptanceCriterion::Extended(check)` with `check.exclusive` (the skeleton's field on `TruthCheck`), wraps the run in `slots::exclusive(|| ...)`. In integration-verify every command already takes every slot (w1, `SlotMode::All`); outside a job `exclusive` changes nothing. In `truths.rs::verify_truth_checks` wrap the run of a `TruthCheck` whose `exclusive` is set the same way, so the mark on an `after_stage` check run by a completion behaves as on a criterion (the daemon's `before_stage` runs in no job and takes no slot).
4. **The concurrent path** (`runner_parallel.rs::run_concurrently`, returning `Result<CollectedResults>`; the stage's reachable check names this function): `k = min(selected.len(), slots::ceiling_now().unwrap_or(1)).max(1)` worker threads, each started with `slots::scoped` inside one `std::thread::scope` (it installs the job pool and the spawn observer, so every command gets its slot and its group anchor recorded in the job's `groups` file). Workers take the next position from an `AtomicUsize`, so criteria start in criterion order. Threads beyond the ceiling would only wait; the ceiling read when the run starts bounds them, and a ceiling raised during the run is used by the next job. Each finished position goes into an `InOrder` buffer (a small pure struct: `push(position, item) -> Vec<item>` returns the prefix that has become complete) under one mutex; the observer is called, under that mutex, for each item of the released prefix. Results come back as a `CollectedResults` built in criterion order, so callers that pair results with indices are unchanged.
5. **An `Err`** from one criterion (a spawn or confinement failure; a failed verdict is no error) sets an abort flag: no worker starts another position, running ones finish. The positions that finished are notified in order (an errored position is skipped), and the `Err` of the lowest position is returned with today's context `Failed to execute criterion: <command>`. Siblings are never signalled: they end by themselves within their own timeouts.
6. **Durations.** In `runner.rs::execute`, replace `result.duration = started.elapsed()` by the time spent before the run plus the run's own duration: `let before = started.elapsed();` before `run_prepared_live`, then `result.duration = before + execution_duration`. `run_prepared_live` measures from after its slot is taken (w1), so a criterion's recorded duration excludes its slot wait (D2.3 c) and still includes the pass-cache lookup, as at 3d7d3271f.
7. **Warnings** (`warn_on_suspicious_stderr`) are printed once after the run, in criterion order, on both paths.

Trap carried to the doctrine stage, which you only report: a stage's `setup` prefixes every criterion, so with concurrent criteria several copies of it run at once in one checkout.

## Tests (names pinned)

runner_parallel_tests.rs. Each test that needs a job enters one on its own thread: `slots::enter_job_pool(JobPool { pool: Pool::new(temp_state_root, Arc::new(|| 4))?, mode, on_wait: Arc::new(|_| {}) })`. Criteria are shell commands with `CommandConfinement::Inherit` and marker files in a `TempDir`; a command that waits for another loops on a file test with a bound (for example 300 rounds of 0.05 s) and exits 1 when the bound passes, so a wrong order fails instead of hanging.
- `standard_criteria_overlap_and_notify_in_order`: two criteria, each writes `up-<i>` and waits for the other's; criterion 0 then sleeps 0.3 s so it finishes last; the flag set, `SlotMode::One`; both pass; the observer saw `[0, 1]`; `results()` are in criterion order.
- `only_selected_criteria_run_under_their_own_indices`: three criteria, `only = {0, 2}`, concurrent: `results()[1]` is criterion 2 and the observer saw `[0, 2]`.
- `outside_a_job_the_flag_runs_one_after_another` and `without_the_flag_a_job_runs_one_after_another`: criterion 1 passes only when criterion 0's end marker exists when it starts.
- `integration_verify_criteria_run_one_after_another`: the same check on an integration-verify stage inside a job with `SlotMode::All`.
- `an_exclusive_criterion_runs_alone`: criteria 0 and 1 each create `running/<i>`, sleep 1 s and remove it, and neither waits for the other: the exclusive taker may hold the gate while only one of them runs, and a criterion that waits for a neighbour the gate keeps out would time out under a correct implementation; criterion 2 is extended with `exclusive: true` and lists `running/` 0.3 s after it starts and again before it exits into a file; all pass, both listings are empty.
- `a_criterion_duration_excludes_its_slot_wait`: ceiling 1; the test holds `all()` from a second `Pool` on the same root for 1 s while the run starts; the criterion `true` reports a duration under 1 s.
- `no_position_starts_after_an_error` as a unit test of the abort rule on the worker loop, and `in_order_releases_only_a_complete_prefix` for `InOrder`.
- truths.rs tests module: `an_exclusive_truth_check_holds_every_slot` (inside a job pool, an exclusive check runs while the test polls `Pool::try_one` from a second handle: `None` while the check runs).
- The existing `runner.rs` test `only_runs_the_named_criteria_under_their_own_indices` stays unedited and passes.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/verify/criteria/runner.rs loom/src/verify/criteria/runner_parallel.rs loom/src/verify/criteria/runner_parallel_tests.rs loom/src/verify/criteria/runner_results.rs loom/src/verify/criteria/config.rs loom/src/verify/goal_backward/truths.rs
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::runner
cargo test --manifest-path loom/Cargo.toml --lib verify::goal_backward::truths
cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard
wc -l loom/src/verify/criteria/runner.rs loom/src/verify/criteria/runner_parallel.rs loom/src/verify/criteria/config.rs
```

## Traps

- `std::thread::scope` threads borrow `stage`, `config` and the `RunSetting`; if one of them is not `Sync`, report the field rather than cloning around it silently.
- The observer may write files (`Progress::acceptance`); calling it under the buffer mutex serialises those writes, which is the point: `progress.jsonl` and `JobResult.criteria` take its order.
- A criterion's live output (`config.live_output`) is opened per criterion index and streams while it runs; it is not reordered.
- Do not start threads for a held criterion or for one outside `only`.

## Report

Files written with line counts; each command and its result; any caller you found that relies on the observer running before the next criterion starts, other than those named; anything left undone.
