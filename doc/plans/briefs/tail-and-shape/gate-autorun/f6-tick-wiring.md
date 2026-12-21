Read doc/plans/briefs/tail-and-shape/common.md first.

# gate-autorun / f6-tick-wiring

Lane: agy helium (gemini-helium), effort high, about 20 minutes. Queued with `--after codex:f1-gate-foundation` in the same message as f1, f2, f3, f4 and f5, so you start when f1-gate-foundation returns. You write the first implementation; a Claude worker fixes any failing test or finding afterwards.

## Problem

Decision C1 needs the daemon's tick to call f4's per-stage decision, and decision C2 needs every job the runner ended to be remembered for the unchanged-tree answer. A recorded answer is a terminal job that never runs, so it never passes the runner's ended list; it still has to reach the gate history once, like every terminal job, because stage gate-results counts it there as an answered job (its history.rs reads the job file `recorded-from`). You wire those three things in host_jobs.rs and nothing else.

## Files you own

- loom/src/orchestrator/core/host_jobs.rs
- loom/src/orchestrator/core/host_jobs_tests.rs (add tests; keep every existing test)

The line `#[path = "gate_autorun.rs"] mod gate_autorun;` is already in host_jobs.rs (the main agent wrote it before f1 started); keep it. f4 writes gate_autorun.rs, so the crate links only once f4 has returned: check your file with `cargo check --lib --profile test` and read an error that names `autorun_gates` as f4's function not yet written. Never edit gate_autorun.rs.

## Read-only context

- `tick_host_jobs` (once per tick, step 10 of `run_tick` in run.rs, after the session inbox drain of step 9), `settle_host_jobs`, `record_gate_run` (calls `host_verify::history::record_ended`, which stage gate-results extends; its signature does not change), `apply_pending` and `apply_record` from `host_verify::apply_retry`, and `apply_retry::unapplied_terminal_records(work_dir) -> Result<Vec<JobRecord>>` (`pub(crate)`: every retained terminal job without an `applied` marker).
- f1's `crate::host_verify::submit::recorded::{remember_run, RECORDED_FROM_FILE}` (`RECORDED_FROM_FILE` is the job file `recorded-from`; `remember_run` skips a job that has it) and `crate::host_verify::store::{load_job_file, save_job_file}`.
- f4's `impl Orchestrator { pub(super) fn autorun_gates(&self) }` in gate_autorun.rs.

## What to build

1. A private `fn remember_ended(work_dir: &Path, record: &JobRecord)` beside `record_gate_run`: `remember_run`, logging an error with `tracing::warn!` (stage, job) and changing nothing about how the job is applied. Call it right after `record_gate_run` in both loops (`tick_host_jobs` and `settle_host_jobs`).
2. A private `fn record_answered(work_dir: &Path)`, called at the start of `tick_host_jobs`, before `apply_pending`: for each record of `unapplied_terminal_records` for which `load_job_file(.., RECORDED_FROM_FILE)` is `Some` and `load_job_file(.., ANSWERED_RECORDED_FILE)` is `None`, call `record_gate_run` and then `save_job_file(.., ANSWERED_RECORDED_FILE, b"1")`, with the private constant `ANSWERED_RECORDED_FILE = "gate-run-recorded"`. The marker makes it once per answered job when application is retried over several ticks; a crash between the two writes leaves at most one duplicate line, which `history::read` already drops by job id. Log a read or write error with `tracing::warn!` and go on.
3. In `tick_host_jobs`, after the `match runner.tick()` block, call `self.autorun_gates()`: ended jobs are recorded first, so the decision sees them; a job it queues starts on the next tick. Keep the early return when there is no runner: `autorun_gates` is called after it, as the runner exists whenever a stage can have a job.
4. Update the module doc: the tick also remembers each ended gate job for decision C2, records each answered job in the gate history, and starts a stage's gate job for decision C1.

## Tests to write

In host_jobs_tests.rs, following the fixtures of the existing tests:

- `an_answered_job_reaches_the_gate_history_once`: an answered terminal job (a source job ended and remembered, then `recorded_answer` and `persist_recorded_answer` and `store::save_current`) is recorded by two ticks that leave it unapplied; `history::read` holds one run for it and a second read of the job file `gate-run-recorded` is `Some`.
- `a_job_the_runner_ended_is_remembered_for_the_unchanged_tree`: after the tick that ends a passing gate job, `submit::recorded::last_full_check` returns it.
- Run the existing tests of the file unchanged.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs
cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e
cargo test --manifest-path loom/Cargo.toml --test daemon_completion_contracts
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/host_jobs.rs loom/src/orchestrator/core/host_jobs_tests.rs
wc -l loom/src/orchestrator/core/host_jobs.rs
```

Run them in the foreground. Until f4 returns the first command cannot link: report that, and the main agent runs it after all workers have returned. A daemon-level test that now sees an extra `autorun-` job: report its name and the assertion; change it only to account for the daemon's job, never to disable the autorun.

## Traps

- Layering: no production file outside `commands` and `cli` may reference `crate::commands`.
- The history line of a runner-ended job is written by `record_gate_run` before `apply_record`; keep that order for the answered job too.
- Never call `submit` from here: the daemon's job goes through f4's `submit_if_idle` only.

## Report

Files changed with line counts; each command above and its result; any existing test whose premise changed; anything left undone.
