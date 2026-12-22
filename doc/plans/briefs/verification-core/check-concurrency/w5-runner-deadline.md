Read doc/plans/briefs/verification-core/common.md first, in full: decisions D2.3, D2.4, D2.7 and D2.8 and the rules bind you. This brief is otherwise self-contained.

# check-concurrency / w5-runner-deadline

Statements about the repository were read at 3d7d3271f, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code; comments, test names and messages hold for a project in any language (a check command, a checkout, its build output), with a toolchain named only where a test needs one; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!`; no names of people, no home or scratch paths. You write no git and nothing under `.loom/`. A test that spawns or signals a process owns it through `crate::test_stand_in` and passes `cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard`.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. Every edit is named below; nothing here asks for a design decision. If an anchor is missing at the stage base, stop and report.

## Problem

D2.3 (b) and (c), D2.3 (d): the daemon starts every queued host job (the job count limit goes), a job's deadline excludes the time its commands waited for a check slot, and a gate job's waited seconds add that wait to the queue wait plan 1 records. The job child (w3) writes the wait to a job file. The skeleton stage wrote that file's type, its constant and its save and load functions (`host_verify/slot_wait.rs`), because stage `worker-tests`, which runs beside this one, reads the same file; you extend the type and own every reader in the files below.

## Files you own

- loom/src/host_verify/slot_wait.rs (exists at the stage base, written by the skeleton stage with an inline `#[cfg(test)] mod tests`; you add to both)
- loom/src/host_verify/mod.rs (no line to add: the skeleton stage declared `slot_wait`; keep the contract session's `#[cfg(test)] mod concurrency_contract_tests;` and `#[cfg(test)] mod contract_hold_contract_tests;` lines)
- loom/src/host_verify/runner.rs
- loom/src/host_verify/history.rs and loom/src/host_verify/tests_history.rs
- loom/src/host_verify/tests_runner.rs, tests_runner_pending.rs, tests_runner_recovery.rs
- loom/src/orchestrator/monitor/hung_latch.rs and loom/src/orchestrator/monitor/hung_latch_hold_tests.rs
- loom/src/orchestrator/core/host_jobs_tests.rs, loom/src/orchestrator/core/inbox_drain/tests_merge_check.rs, loom/tests/host_verification_e2e.rs
- Planned edits of frozen tests (one line each, listed in the stage's INTEGRITY paragraph): loom/src/host_verify/runner_orphan_contract_tests.rs, loom/tests/host_verification_contracts.rs, loom/tests/host_verification_contracts/support.rs, and any frozen file the search in step 4 finds.

## Pinned API (`crate::host_verify::slot_wait`; w3 calls `save_slot_wait`, the contract session calls both)

```rust
pub(crate) const SLOT_WAIT_FILE: &str = "slot-wait.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SlotWait {
    pub(crate) waited_ms: u64,
    pub(crate) waiting_since: Option<DateTime<Utc>>,
}
impl SlotWait {
    /// waited_ms, plus now - waiting_since when a command waits now (never negative).
    pub(crate) fn total(&self, now: DateTime<Utc>) -> Duration;
}
impl From<&crate::verify::criteria::slots::WaitState> for SlotWait { /* waited -> ms, waiting_since copied */ }

/// The job file SLOT_WAIT_FILE of job `job_id`: `store::save_job_file` for a
/// Check, Complete, VerdictComplete or Freeze job; the test-job store's job
/// file for a Test job.
pub(crate) fn save_slot_wait(work_dir: &Path, kind: JobKind, stage_id: &str, job_id: &str, wait: &SlotWait) -> Result<()>;
/// None when the file is absent. A file that does not parse is an error.
pub(crate) fn load_slot_wait(work_dir: &Path, kind: JobKind, stage_id: &str, job_id: &str) -> Result<Option<SlotWait>>;
```

`WaitState` (w1, `crate::verify::criteria::slots`): `pub(crate) struct WaitState { pub(crate) waited: Duration, pub(crate) waiting_since: Option<DateTime<Utc>> }`. The Test arm uses the skeleton's job-file functions of the test-job store (`host_verify::test_jobs`); if the skeleton gives a test job no job-file function, stop and report the store functions it has.

## Steps, in order

1. **slot_wait.rs**: read it at the stage base. The skeleton stage wrote `SLOT_WAIT_FILE`, `SlotWait`, `save_slot_wait` and `load_slot_wait` as pinned above. Its items are `pub`, not `pub(crate)`; leave them. Add what is missing of the API above: `SlotWait::total` and the `From<&WaitState>` conversion (w1's type), with a test for each in its inline tests module. Change no signature the skeleton wrote: `worker-tests` calls `load_slot_wait`.
2. **runner.rs** (anchor each by symbol):
   - Delete `const DEFAULT_SLOTS` with its doc line, the field `pub slots: usize` of `RunnerConfig`, `slots: DEFAULT_SLOTS,` in `RunnerConfig::daemon_default`, and the words ", two jobs at once" in its doc comment ("The running loom binary's `stage verify-host`.").
   - `start_queued`: delete the `if self.running.len() >= self.config.slots { break; }` block; its doc becomes "Step 3: promote waiting jobs, then start every queued job." and the doc of `tick` drops "while a slot is free".
   - `RunningJob` gains `kind: JobKind`, set in `start` from `record.kind`; when the skeleton stage gave it a `test: bool`, `kind` replaces that field.
   - `overrun(job)` becomes `overrun(work_dir: &Path, job_id: &str, job: &RunningJob) -> Option<String>`: when `job.started.elapsed() > job.deadline`, read `load_slot_wait(work_dir, job.kind, &job.stage_id, job_id)` (absent, or an error logged with `tracing::warn!`, counts as no wait) and end the job only when `elapsed > deadline + wait.total(Utc::now())`. The detail text stays exactly `deadline of {} s passed` (tests assert it). The output cap check is unchanged. The file is read only once the plain deadline has passed, so a job within its budget costs no read.
3. **history.rs** `record_ended`: plan 1 sets `GateRun.waited_secs` from `queued_at` to `started_at`. Add the job's slot wait: `load_slot_wait(work_dir, record.kind, &record.stage_id, &record.id)`, `total(record.finished_at.unwrap_or_else(Utc::now))`; sum the queue wait and the slot wait in milliseconds and keep whole seconds (`/ 1000`), so the two parts do not each lose a fraction. A missing or unreadable file adds nothing (log an unreadable one). No field is added to `GateRun`. Plan 1's tests `wait_seconds_come_from_queue_and_start` (`plan_stats/tests_gates.rs`) and `a_run_records_its_class_and_the_seconds_it_waited` (`tests_history.rs`) stay green. Add to tests_history.rs `a_run_adds_the_seconds_its_commands_waited_for_a_slot` (a record queued 10 s before it started, a slot-wait file of 2,500 ms: `waited_secs == 12`).
4. **Fixtures that set the job count.** Remove the line `slots: 1,` (or `slots,`) from every `RunnerConfig` literal: `tests_runner.rs::shell` (its signature becomes `pub(super) fn shell(script: &str) -> RunnerConfig`; drop the second argument at every call site: tests_runner.rs, tests_runner_pending.rs, tests_runner_recovery.rs, runner_orphan_contract_tests.rs), `host_jobs_tests.rs`, `inbox_drain/tests_merge_check.rs`, `loom/tests/host_verification_e2e.rs`, `loom/tests/host_verification_contracts.rs` (`sleeper`), `loom/tests/host_verification_contracts/support.rs` (`verify_host_runner`). Then run `rg -n 'slots:|[^_a-z]shell\(' loom/src/host_verify loom/src/orchestrator loom/tests` and read every hit (a call such as `shell(&format!(..), 2)` holds a parenthesis, so no narrower pattern finds them all; `CommandSpec::shell(` is another function); edit each remaining one the same way. The skeleton stage's `skeleton_contract_tests.rs` (frozen) and `tests_test_routing.rs` build their configuration from `RunnerConfig::daemon_default()` and set no job count, so they need no edit; list in your report every file whose name ends `contract_tests.rs` or `contracts.rs` or that sits under `loom/tests/*contracts*` you edited, with the line.
5. **Tests whose premise was the job limit.**
   - tests_runner.rs: replace `one_slot_runs_queued_jobs_one_after_the_other` with `every_queued_job_starts_on_one_tick`: two stages queued, `shell("sleep 0.3")`, one `runner.tick()`: both records are `Running`; then tick until both are terminal.
   - tests_runner_pending.rs: `a_waiting_check_becomes_current_while_every_slot_is_busy` was built on a runner of one job (stage-b queued could not start). Rename it `a_waiting_check_becomes_current_when_the_running_check_ends`; drop the stage-b part and its first `tick_until(.., "stage-b", running)`; release stage-a and tick until stage-a's current record is the waiting job's id (Queued or Running); keep the second half ("Exercise promotion while a slot was already occupied") unchanged. `a_waiting_check_runs_after_the_running_check_ends` needs only the `shell` edit.
   - tests_runner.rs gains `a_slot_wait_extends_the_deadline`: the script `format!("sleep 2; {PASS}")`, `with_deadline_override(Duration::from_secs(1))`; right after the job is Running, the test saves `SlotWait { waited_ms: 0, waiting_since: Some(Utc::now()) }` for it; tick until terminal: the job passed (its deadline did not end it). The existing `a_job_past_its_deadline_fails_and_its_child_and_criteria_die` stays and still asserts `deadline of 1 s passed`.
6. **hung_latch.rs** `host_job_holds_session` / `job_holds`: the hold of a running job lasts `job_deadline_secs(stage)` plus the job's slot wait (`load_slot_wait` for the record's kind, stage and id, `total(now)`; absent or unreadable: none), so a session whose job waits for slots is not escalated as hung inside its budget. Pass the wait into `job_holds` as an argument; keep its other rules. Update the doc comment ("counted from its start, or from its queueing while it waits for a slot") to name both waits. Add to hung_latch_hold_tests.rs `a_job_waiting_for_a_check_slot_holds_past_its_deadline`.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo check --manifest-path loom/Cargo.toml --tests
rustfmt --edition 2021 --check loom/src/host_verify/slot_wait.rs loom/src/host_verify/runner.rs loom/src/host_verify/history.rs loom/src/orchestrator/monitor/hung_latch.rs
cargo test --manifest-path loom/Cargo.toml --lib host_verify::slot_wait
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_runner
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_history
cargo test --manifest-path loom/Cargo.toml --lib host_verify::runner_orphan_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::hung_latch
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs
rg -n 'DEFAULT_SLOTS|slots: 1' loom/src loom/tests
```

The last command must print nothing. The crate compiles once w1 (the `WaitState` type) and w3 have returned too. Do not wait: finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Traps

- `total` never goes negative: a `waiting_since` in the future (clock step) counts as zero.
- The runner's tick is single-threaded and must not block: `load_slot_wait` is one small bounded read; never wait or retry in it.
- Do not change `budget_for_job` or any deadline figure: only the comparison in `overrun` and in `job_holds` adds the wait.

## Report

Files changed with line counts; each command and its result; every frozen file you edited and the line; any `RunnerConfig` or `shell` call site the search found beyond those named; anything left undone.
