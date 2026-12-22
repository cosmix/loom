# w5-job-routing: JobKind::Test and the routing of the runner, the child and the store

Read `doc/plans/briefs/verification-core/common.md` in full first. Stage `verification-skeleton` of plan `verification-core`: it merges the shared types, registrations and stubs that four later stages touch, so they run side by side. A stub is `todo!("replaced by stage <id>")` behind an entry point nothing reaches before that stage merges. You settle no design question: where this brief is silent or the tree contradicts it, stop and report.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

Statements about the repository were read at commit 62beb743c; the files named here are identical at 3d7d3271f. Plan 1 rewrites `loom/src/host_verify/{mod,child,child_complete,store,history}.rs` and `loom/src/plan_stats/{record,gates}.rs` before this stage runs: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. A listed name that is missing at the stage base: stop and report the name you found.

Rules: production files at most 400 lines, functions at most 50 (`wc -l` each file you grow; over the limit, report instead of editing past it). Compile with `cargo check --manifest-path loom/Cargo.toml --lib --profile test`; format only your own files with `rustfmt --edition 2021 <files>`. Never run clippy, the whole suite or a formatter over the project. Never run git commit or loom stage commands. Edit only the files under "Files you own". No fetch, no install.

## Files you own

- `loom/src/host_verify/mod.rs`
- `loom/src/host_verify/store.rs`
- `loom/src/host_verify/store/groups.rs`
- `loom/src/host_verify/store/live_log.rs`
- `loom/src/host_verify/store/slots.rs`
- `loom/src/host_verify/runner.rs`
- `loom/src/host_verify/runner_records.rs`
- `loom/src/host_verify/child.rs`
- `loom/src/host_verify/child_watchdog.rs`
- `loom/src/host_verify/signals.rs`
- `loom/src/host_verify/apply.rs`
- `loom/src/host_verify/tests_test_routing.rs`
- `loom/src/verify/criteria/runner.rs`
- `loom/src/verify/criteria/mod.rs`

**Tier note:** this worker is above the floor because its edits sit on paths existing tests drive (the runner, the child, its watchdog, restart recovery, the store's path functions): a mistake changes how every gate job runs. Keep these existing tests green and run them: `host_verify::tests_runner`, `tests_runner_group`, `tests_runner_pending`, `tests_runner_recovery`, `tests_store`, `tests_child`, `tests_apply`, `tests_apply_recovery`, `tests_history`, `tests_live_log`, and `host_verify::child_watchdog`.

## Setup the main agent has done before you start

`host_verify/mod.rs` holds `pub mod test_jobs;`, `mod child_test;` and `pub mod slot_wait;` and the three files exist with one doc line each. Worker `w4-test-jobs` writes them in parallel. **First step, within minutes:** add `Test` to `JobKind` in `mod.rs` (doc comment: the confined command of `loom test`), its `name` arm `Self::Test => "test"`, and update the doc comment of `name`; then the other arms below. w4 compiles against your variant. Your compile needs w4's functions: their signatures are listed here; if the compile fails on them, finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Report an error of any other kind.

## Task

A test job is a `JobRecord` with `kind: JobKind::Test`, `head` and `tree_digest` empty, `session_id` empty, `cache` default, `criteria: None`, stored under `<state root>/verification/<stage>/tests/<job>/` and never named by `current.json` or `pending.json`. Every runner and child step reaches its record through `current.json`; you add one routing function and use it at the six sites of section 2, so a test job is started, held, settled, overrun, killed and interrupted like a gate job and a gate job's path is unchanged. No cap on host jobs is added.

Available from w4 (`crate::host_verify::test_jobs`): `load_record(work_dir, stage_id, job_id) -> Result<Option<JobRecord>>`, `save_record(work_dir, &JobRecord) -> Result<()>`, `pub(crate) fn queued(work_dir) -> Result<Vec<JobRecord>>`, `pub(crate) fn running(work_dir) -> Result<Vec<JobRecord>>`, `pub(crate) fn deadline_secs(work_dir, &JobRecord) -> Result<u64>`, `pub const TESTS_DIR: &str = "tests"`.

### 1. Store (`store.rs`, `store/groups.rs`, `store/live_log.rs`, `store/slots.rs`)

- `job_rel(stage_id, job_id)` becomes `job_rel(work_dir: &Path, stage_id: &str, job_id: &str)` and resolves to `verification/<stage>/tests/<job>` when that directory exists (an `std::fs::symlink_metadata` lookup that is a directory; a hint only: every later open goes through `open_safely`, which refuses a link at any component), else to `verification/<stage>/<job>` as today. Update every caller (`job_dir`, `load_job_record`, `append_progress`, `read_progress`, `save_result`, `load_result`, `save_criterion_log`, `save_job_file`, `load_job_file`, `open_child_log`, `job_file_rel`, and the callers in `groups.rs`, `live_log.rs`, `slots.rs`; `rg -n 'job_rel\(' loom/src`). Every one already has `work_dir` in scope; where a helper has none, thread it. `stage_ids` and `job_ids` stay as they are: `tests` is not a 32-hex name, so a test directory is never a gate job directory, and `retention` never prunes it.
- New in `store.rs`:

```rust
/// The record that decides whether job `job_id` may still run: the stage's
/// current record, or, for a test job (it never holds the current slot), its
/// own record. The current record is returned whichever job it names, so a
/// caller still sees that another job took the slot.
pub(crate) fn live_record(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<JobRecord>> {
    if let Some(record) = super::test_jobs::load_record(work_dir, stage_id, job_id)? {
        return Ok(Some(record));
    }
    load_current(work_dir, stage_id)
}
```

  A job id that is not 32 hex returns the error `load_record` raises; callers already pass valid ids.

Also in `store.rs`: `impl StageLock { pub(super) fn from_fd(fd: OwnedFd) -> StageLock }`, the constructor w4's `test_jobs::lock_tests` calls (the field stays private).

### 2. Sites that move to `live_record`

- `runner.rs` `check_held`: `store::load_current(&self.work_dir, &stage_id)?` becomes `store::live_record(&self.work_dir, &stage_id, job_id)?`.
- `runner_records.rs` `compare_and_set`: load with `live_record`; when the loaded record is a test job (`record.kind == JobKind::Test`) save it with `test_jobs::save_record`, else `store::save_current`. The lock is the stage lock as today.
- `runner_records.rs` `fail_unheld_running`: after the loop over `store::stage_ids`, also walk `test_jobs::running(work_dir)`: a record with `pid.is_none()` that `held` does not hold is failed with `compare_and_set` exactly like the current record (`NEVER_STARTED`).
- `child.rs` `load_running`: `store::load_current` becomes `store::live_record(work_dir, stage_id, job_id)`; the two `ensure!` checks stay.
- `child_watchdog.rs` `start`: the `still_current` test reads `store::live_record(&work_dir, &stage_id, &job_id)`.
- `signals.rs` `recover_after_restart`: after the per-stage loop, for each record of `test_jobs::running(work_dir)`: under `store::lock_stage`, set `state = Interrupted`, `detail = Some(RESTART_DETAIL)`, `finished_at = now`, save with `test_jobs::save_record`, push it to `interrupted` and let the existing `kill_groups` loop stop its groups. A running test job is never restarted. Queued test jobs are left alone, as queued gate jobs are. `retire_historical_groups` stays gate-only.
- `runner.rs` `holds_stage`: ignore test jobs, so a running test job never makes `stop_running_check` fail a landing. `RunningJob` does not keep the kind: add `test: bool` to it, set in `start` from `record.kind == JobKind::Test`, and filter on it.
- `runner.rs` `queued_records`: after the loop, `match test_jobs::queued(work_dir) { Ok(records) => queued.extend(records), Err(error) => warn_job("-", "could not list queued test jobs", &error) }`, before the sort by `queued_at`. The promote step and `pending.json` are untouched.

The other readers of `current.json` and `pending.json` keep `load_current` and `load_pending`; none is yours to edit. Read at 1d0bfb57d:

| Reader | Why it stays |
| --- | --- |
| `submit.rs`, `submit_quiet.rs`, `pending.rs`, `verdict_complete.rs`, `verdict_reuse.rs`, `store/slots.rs` | they manage the gate's two slots, which a test job never holds |
| `results.rs`, `child_contracts.rs`, `wait_state.rs`, `stage_service/contracts_choices.rs`, `commands/stage/verdict_wait/held.rs`, `status/data/{verdict_completion,contract_testing}.rs` | they ask about one gate job by id or by kind |
| `commands/stage/merge.rs`, `commands/stage/state/loop_recovery/mod.rs`, `submit::cancel` | they end the gate's job; the takedown or the drain of stage `worker-tests` ends the test jobs |
| `orchestrator/monitor/hung_latch.rs` | it holds the escalation of a session that waits on a gate job; one `loom test` call returns within about 100 seconds |
| `orchestrator/core/gate_autorun.rs` (through `live_job`), `orchestrator/core/event_handler/takedown_jobs.rs`, `commands/hook/idle_stop.rs` | stage `worker-tests` decides them: the automatic gate waits for a live test job, a takedown cancels test jobs, the idle-stop hook does not count one |

A reader you find that this table does not name: report it.

### 3. Arms of the exhaustive matches

- `mod.rs` `JobKind::name`: `Test => "test"` (done in your first step).
- `child.rs` `run_job`: `JobKind::Test => child_test::run(work_dir, &record),` inside the existing match, after `load_running`, the watchdog and `record_groups`; the result is saved by the existing `store::save_result`. Add `use super::child_test;` as the file does for `freeze`.
- `apply.rs` `apply_finished`: `JobKind::Test => Applied::Ignored("a test job changes no stage".to_string()),`.
- `runner.rs` `budget_for_job`: `JobKind::Test => test_jobs::deadline_secs(work_dir, record)?,` (the request timeout plus 120 s).

### 4. Non-exhaustive sites: decisions (no edit unless marked)

| Site | Decision |
| --- | --- |
| `history.rs` `is_gate_run` | falls through: `matches!` lists Check, Complete, VerdictComplete, so a test job writes no gate history line |
| `wait.rs` `awaits_application` | falls through to `false`: no session waits on a test job |
| `wait_state.rs` `state_path` | falls through to `<stage>-test.json`; unreachable, `loom test` never uses the wait path |
| `wait_report.rs` run-limit notice | falls through to `None` |
| `submit.rs` (two sites) and `submit_coverage.rs` | never reached: a test job is not submitted through `submit`; `CHECK_BEHIND_RUN` reads `current`, which a test job never is |
| `apply_retry.rs` `give_up` | falls through to the generic note |
| `verdict_reuse.rs`, `status/data/{verdict_completion,contract_testing}.rs`, `verify/contracts/trial_receipt.rs` | compare the kind to one named kind: a test job never matches |
| `submit_recorded.rs` `recorded_key` | falls through to `None`: a test job is never recorded |

Read each site at the stage base; if one has become an exhaustive match, add the arm and report it.

### 5. `verify::criteria`

`runner.rs`: `pub(super) fn expanded_setup` becomes `pub(crate) fn expanded_setup`. `criteria/mod.rs`: `#[allow(unused_imports)] // used by stage worker-tests` then `pub(crate) use runner::expanded_setup;` beside the other `pub(crate) use` lines.

### Tests (new file `host_verify/tests_test_routing.rs`, declared `#[cfg(test)] mod tests_test_routing;` in `mod.rs`; build on the `tests_runner.rs` helpers `state_root` and `STAGE`, on `running_record` of `tests_runner_recovery.rs`, and a real child in the manner of `tests_runner.rs`; a test job record is built by a local helper with kind Test and saved with `test_jobs::save_record` and `test_jobs::save_request` (`timeout_secs: 60`): the runner reads a test job's deadline from its request and fails a job without one)

Build the runner's configuration as `let mut config = RunnerConfig::daemon_default()?; config.program = "/bin/sh".into(); config.args_prefix = vec!["-c".into(), script.into(), "sh".into()];`, never through `tests_runner::shell` and never as a `RunnerConfig` literal: stage check-concurrency deletes the job count both carry, and a file it does not own must compile afterwards. The same holds for the frozen `skeleton_contract_tests.rs`.


- `a_queued_test_job_is_started_by_one_tick_and_never_named_by_a_slot`: after one `tick`, the record is `Running` with a pid; `current.json` and `pending.json` do not exist; `store::job_ids` is empty; `child.log` and `groups` exist under `tests/<job>/`.
- `a_gate_job_runs_beside_a_test_job_of_the_same_stage`: both held; `holds_stage` is true for the gate job only.
- `a_test_job_is_settled_from_its_own_result`: a child that writes `result.json` ends the record `Passed` or `Failed`.
- `a_running_test_job_is_interrupted_by_restart_recovery`: `recover_after_restart` returns it `Interrupted` with the restart detail; a queued test job is untouched.
- `an_unheld_running_test_job_is_failed_like_a_gate_job`.
- `the_watchdog_does_not_stop_a_test_job_that_is_not_current`.
- `apply_finished_ignores_a_test_job`; `a_test_job_writes_no_gate_history`.
- `job_rel_prefers_the_tests_directory_and_only_when_it_exists`.

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_test_routing
cargo test --manifest-path loom/Cargo.toml --lib host_verify::
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria
wc -l loom/src/host_verify/{store,runner,child,mod}.rs
rustfmt --edition 2021 --check <each file you edited>
```

`host_verify::` is the module filter of the whole host_verify unit-test tree; it is the one wide run allowed here because every site above sits on its paths. The files at the limit: `child.rs` 364, `runner.rs` 372, `store.rs` 331 at 1d0bfb57d; if an edit would pass 400 lines, extract the new code into a new file you add to the report and tell the main agent.

## Report

Files changed; the commands you ran with their results; anything the tree contradicted; assumptions; any file outside your list that needed an edit (name it, do not edit it).
