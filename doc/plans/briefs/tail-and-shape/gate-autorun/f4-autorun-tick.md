Read doc/plans/briefs/tail-and-shape/common.md first.

# gate-autorun / f4-autorun-tick

Lane: agy neon (gemini-4-neon), effort medium, about 28 minutes. Queued with `--after codex:f1-gate-foundation` in the same message as f1, f2, f3, f5 and f6, so you start when f1-gate-foundation returns. You write the first implementation; a Claude worker fixes any failing test or finding afterwards.

## Problem

Decision C1: when the last writing worker of a standard stage has returned and the worktree differs from the last ended gate job, the daemon submits the stage's gate job itself (a Check job with no criterion selection; the job is a first run or a continued run by the record, which stage gate-results decides inside the job, so the request keeps its shape); for an integration-verify stage it does so when the stage session starts. Workers finished at minute 95 and the first gate run started at minute 167 in the measured stage: the gate waited for the session to decide. f1 built the decision (`crate::host_verify::submit::quiet`) and the record of ended runs (`crate::host_verify::submit::recorded`). You write the module that runs the decision for each stage; f6 calls it from the daemon tick and records every ended gate job. Stage gate-autorun owns asking; what a job executes belongs to stage gate-results.

## Files you own

- loom/src/orchestrator/core/gate_autorun.rs (new)
- loom/src/orchestrator/core/gate_autorun_tests.rs (new)

Before f1 started, the main agent wrote into loom/src/orchestrator/core/host_jobs.rs the line `#[path = "gate_autorun.rs"] mod gate_autorun;` and created gate_autorun.rs empty, so your tests compile against it. f6 owns host_jobs.rs from then on: it calls your `autorun_gates` from `tick_host_jobs`, so the crate links only once both of you have returned; check your own file with `cargo check --lib --profile test` and read errors that name `autorun_gates` in host_jobs.rs as f6's call arriving before your function (write the `impl Orchestrator` block first). f5 owns churn.rs; f3 submit.rs.

Read-only, never edited: loom/src/host_verify/submit/autorun_contract_tests.rs (frozen), f1's modules, loom/src/orchestrator/core/host_jobs.rs (f6), orchestrator.rs and run.rs (the sibling agy plan owns orchestrator.rs; you only read `Orchestrator`'s fields), mod.rs (no new line there: gate_autorun is a child of host_jobs).

## Read-only context

- `loom/src/orchestrator/core/host_jobs.rs` (f6's): `tick_host_jobs` (runs once per tick, step 10 of `run_tick` in run.rs, on the same thread as the session inbox drain of step 9), `settle_host_jobs`, `record_gate_run`, the `#[path = "host_jobs_tests.rs"] mod tests;` pattern.
- `Orchestrator` fields you read: `config.work_dir`, `config.repo_root`, `active_sessions: HashMap<String, Session>` (key: stage id; `Session { id, session_type, .. }`, `SessionType::Stage` for both standard and integration-verify sessions).
- f1's `host_verify/submit_quiet.rs` (module `crate::host_verify::submit::quiet`) (all `pub(crate)`): `tree_writers(work_dir, stage_id, session_id) -> TreeWriters { out, native, started, quiet_key }` with `writing()`; `AutorunKind { Standard, IntegrationVerify }`; `AutorunMarker { session_id, quiet_key, job_id: Option<String> }`; `AutorunView { kind, session_id, writing, started, settled, quiet_key, marker, live }`; `AutorunAction { Wait, CancelOwn, Evaluate }`; `decide_autorun(&AutorunView) -> AutorunAction`; `live_job(work_dir, stage_id) -> Result<Option<JobRecord>>`; `submit_if_idle(work_dir, &SubmitRequest, now) -> Result<Option<JobRecord>>`; `cancel_own_autorun(work_dir, stage_id, reason) -> Result<Option<JobRecord>>`; `load_autorun_marker`, `save_autorun_marker`; `AUTORUN_REQUEST_PREFIX` (`"autorun-"`).
- f1's quiet period and marker check, also in the quiet module: `QUIET_PERIOD_SECS` (90), `settled_quiet(work_dir, stage_id, session_id, &TreeWriters, now) -> Result<bool>` (writes `autorun-quiet.json` when the quiet key changes; true once the writers have been quiet under one key for 90 seconds), `AutorunMarker { session_id, quiet_key, job_id: Option<String> }`, `AutorunView`'s `settled` field, `marker_holds(work_dir, stage_id, &AutorunMarker) -> Result<bool>` (false when the marked job ended Interrupted, or Cancelled before any session joined it), `requested_only_by_autorun(&JobRecord) -> bool` (a Check every request of which is the daemon's, any state).
- f1's `host_verify/submit_recorded.rs` (module `crate::host_verify::submit::recorded`): `gate_inputs(stage, work_dir) -> Result<String>`, `last_full_check(work_dir, stage_id) -> Result<Option<RecordedRun>>` (`RecordedRun { record, result, inputs }`), `remember_run(work_dir, record) -> Result<()>`.
- Tree reading as the daemon does it: `crate::git::worktree::stage_worktree_path(stage, repo_root)`, `crate::git::worktree::WorktreeGit::pinned(repo_root, worktree)`, `crate::host_verify::digest::{head_in, tree_digest_in}` (host_verify/child.rs `JobTree::resolve` and `JobTree::differences` show the pattern).
- The contract phase: a version 2 standard stage with a non-empty `stage.contracts` and no `crate::verify::contracts::store::load_freeze(work_dir, stage_id)?` record is still writing its contracts.
- `crate::verify::criteria::CachePolicy::from_env()`: `Use` unless the operator set `LOOM_ACCEPTANCE_CACHE=0`.

## What to build

1. gate_autorun.rs, declared in host_jobs.rs by the main agent as `#[path = "gate_autorun.rs"] mod gate_autorun;`. Doc: decision C1, the evidence (writing subagents of the session from the subagent ledgers, native units from the native-worker records), read on every tick because the daemon receives no event when a subagent returns (a Claude stop reaches only the lifecycle journal), and the guarantees in the INVARIANTS below.

   ```rust
   #[derive(Debug, Clone, PartialEq, Eq)]
   pub(super) enum AutorunOutcome {
       /// Not a stage the daemon gates now, or nothing changed.
       Idle,
       /// The daemon's own check was cancelled: a writer started after it.
       Cancelled(String),
       /// The last ended full check ran on this HEAD, tree and gate inputs.
       AlreadyChecked,
       /// A full check was queued; the job id.
       Submitted(String),
       /// A job became live between the decision and the submission.
       Busy,
   }

   impl Orchestrator {
       pub(super) fn autorun_gates(&self);
   }

   pub(super) fn autorun_stage(
       work_dir: &Path,
       repo_root: &Path,
       stage_id: &str,
       session_id: &str,
       now: DateTime<Utc>,
   ) -> Result<AutorunOutcome>;
   ```

   - `autorun_gates`: for each entry of `self.active_sessions` whose session type is `Stage`, call `autorun_stage(work_dir, repo_root, stage_id, &session.id, Utc::now())`. Log `Submitted` and `Cancelled` with `tracing::info!` (stage, job); log an error with `tracing::warn!` and go on: one stage never stops another or the tick.
   - `autorun_stage`, in order: load the stage; return `Idle` unless it is `StageStatus::Executing`, `stage.session.as_deref() == Some(session_id)`, and its type is `Standard` (and not in its contract phase) or `IntegrationVerify`. Read `tree_writers`, then `settled = settled_quiet(work_dir, stage_id, session_id, &writers, now)?` (called on every tick, writing or not: it writes only when the key changes), then `load_autorun_marker` and keep the marker only when `marker_holds` says so (a marker whose check was interrupted by a daemon restart, or cancelled before a session joined it, no longer closes its quiet point), then `live_job`; build the `AutorunView` (`settled` included) and match `decide_autorun`:
     - `Wait`: `Idle`.
     - `CancelOwn`: `cancel_own_autorun(work_dir, stage_id, CANCEL_REASON)`; `Cancelled(id)` when it cancelled one, else `Idle`. `CANCEL_REASON` = "a worker started after the daemon started this check; the tree is changing".
     - `Evaluate`: a private `evaluate` (keep functions under 50 lines) reads HEAD and the tree digest through `WorktreeGit::pinned`, computes `gate_inputs`, and when `last_full_check` holds a run with equal `record.head`, `record.tree_digest` and `inputs`, saves the marker `AutorunMarker { session_id, quiet_key, job_id: None }` and returns `AlreadyChecked`. Otherwise it builds `SubmitRequest { stage_id, session_id, request_id: &format!("{AUTORUN_REQUEST_PREFIX}{}", new_job_id()), kind: JobKind::Check, head, tree_digest, cache: CachePolicy::from_env(), criteria: None }` and calls `submit_if_idle`: `Some(job)` saves the marker with `job_id: Some(job.id)` and returns `Submitted(job.id)`; `None` returns `Busy` and saves nothing, so the next tick decides again.

   - The job carries the stage session's id on purpose: a later `loom check` of that session on the same tree joins it (`submit_coverage::covers`), and an uncovered check of the same session waits behind it instead of cancelling it (`waits_behind`).

## Tests to write

The plan's integration-verify stage requires `a_returned_writer_gets_one_full_check` by name (its acceptance checks `a_returned_writer_gets_one_full_check ... ok`): the name is pinned there and must not change.

gate_autorun_tests.rs, declared in gate_autorun.rs as `#[cfg(test)] #[path = "gate_autorun_tests.rs"] mod tests;`. Use `crate::host_verify::tests_complete_support::{Fixture, STAGE, SESSION}` (`Fixture::new(StageType::Standard, 2)` gives a git repo, the stage worktree, an executing stage owned by `SESSION`, its plan and config). Write ledger rows into `<work_dir>/subagents/<STAGE>/starts.jsonl` and `lifecycle.jsonl` by copying the `start_at`, `stop_row` and `stop_at` helpers of loom/src/commands/verify_timing_tests.rs into this file (stop rows must be observed after the start). Change the tree by writing a file into `fx.worktree`. Every test passes its own `now` to `autorun_stage`: the quiet period is 90 seconds from the first call that sees the stage quiet, so a test that expects a submission calls once at `t0` (`Idle`, the quiet period starts) and again at `t0 + 91 s`; "a returned writer" below means that pair of calls.

- `a_returned_writer_gets_one_full_check`: engineer started and stopped, tree changed: `Submitted(id)`; the current record is that job, kind `Check`, `criteria: None`, session `SESSION`, one request starting with `autorun-`; a second call is `Idle` (live job); after the test ends the job (`store::save_current` with `JobState::Passed`) a third call is `Idle` (same quiet point).
- `a_writer_out_submits_nothing`: engineer started, no stop: `Idle` and no current record.
- `a_writer_starting_cancels_the_daemon_check`: after `Submitted`, a new start row with no stop: `Cancelled(id)` and the record is `Cancelled`.
- `a_session_joined_check_is_not_cancelled`: after `Submitted`, push `"r1"` into the record's `requests` (`save_current`), start a writer: `Idle` and the record still `Queued`.
- `a_tree_already_checked_is_not_checked_again`: make a finished full check of the current HEAD and digest through `submit`, then call `crate::host_verify::submit::recorded::note_gate_inputs(&fx.work_dir, &record)` yourself (f3 wires that call into `submit` beside you; until it does, `remember_run` records nothing without it, and the call is idempotent afterwards), then `save_current` (`Passed`), `save_result` and `remember_run`; then a returned writer: `AlreadyChecked`, no new job, the marker saved with `job_id: None`.
- `an_integration_verify_session_gets_its_check_without_workers`: `Fixture::new(StageType::IntegrationVerify, 2)`: `Submitted`.
- `a_standard_stage_without_writers_gets_nothing`: `Idle`.
- `a_stage_writing_its_contracts_gets_nothing`: give the stage one contract with `update_stage` (a `crate::plan::schema::ContractSpec`, the type `Stage::contracts` holds), no freeze record, a returned writer: `Idle`.
- `the_gate_waits_the_quiet_period_after_the_last_return`: engineer started and stopped, tree changed: `Idle` at t0, `Idle` at t0 + 89 s, `Submitted` at t0 + 91 s. Rejects a daemon that starts the gate in the gap between two waves of workers.
- `a_writer_starting_inside_the_quiet_period_restarts_it`: quiet seen at t0; a second engineer's start and stop rows at t0 + 60 s; `Idle` at t0 + 91 s; `Submitted` at t0 + 152 s.
- `an_interrupted_autorun_is_submitted_again`: after `Submitted(id)`, set that record `Interrupted` with `finished_at` (`store::save_current`, as a daemon restart does); the next call, with the same ledgers, is `Submitted` with another id. Rejects a marker that keys on the quiet point alone, which leaves the stage without a gate after a restart.
- `an_own_cancelled_autorun_is_submitted_again_but_a_joined_one_is_not`: after `Submitted(id)`, mark the record `Cancelled` with requests `[autorun-..]`: the next call submits again; repeat with the record's requests also holding `r1`: the next call is `Idle`.

- `a_stage_of_another_session_gets_nothing`: `autorun_stage(.., "session-b", ..)`: `Idle`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::gate_autorun
cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::autorun_contract_tests
cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e
cargo test --manifest-path loom/Cargo.toml --test daemon_completion_contracts
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/gate_autorun.rs loom/src/orchestrator/core/gate_autorun_tests.rs
wc -l loom/src/orchestrator/core/gate_autorun.rs
```

Run them in the foreground. A test of another worker's file that now sees an extra `autorun-` check job (an integration-verify stage with a session, or a standard stage whose fixture writes subagent starts) is a test whose premise C1 changed: report its name and the assertion; change it only to account for the daemon's job, never to disable the autorun.

## Traps

- Layering: no production file outside `commands` and `cli` may reference `crate::commands` (loom/tests/layering_contracts.rs `only_cli_and_commands_import_commands`). Everything you need is in `host_verify`.
- Never call `submit` directly: it supersedes a live check of another tree. `submit_if_idle` is the only submission path for the daemon's job.
- Never cancel with `submit::cancel`: it cancels the waiting slot and any kind of job. `cancel_own_autorun` cancels only a check every request of which is the daemon's.
- The tick is single-threaded and must not block: read the tree only for `Evaluate` (once per quiet point), never on `Wait`.
- The tree digest is relative to HEAD: compare HEAD and digest together.
- An `Evaluate` that fails (an unreadable worktree) saves no marker, so it is retried each tick and logged each time; that is the intended bound (the marker would otherwise hide a gate that never ran). Keep the log at `warn`.
- Run tests in the foreground.

## Report

Files changed with line counts; each command above and its result; any existing test whose premise changed, with its name and what you did; anything left undone.
