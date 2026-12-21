Read doc/plans/briefs/tail-and-shape/common.md first.

# gate-autorun / f3-recorded-reuse

Lane: codex sol (gpt-6.2-sol), effort high, about 25 minutes. Queued with `--after codex:f1-gate-foundation` in the same message as f1, f2, f4, f5 and f6, so you start when f1-gate-foundation returns. You write the first implementation; a Claude worker fixes any failing test or finding afterwards.

## Problem

Decision C2: `loom check <stage>` and `loom stage complete <stage>` on an unchanged tree return the last ended job of the same kind and selection, pass or fail, marked as recorded, and run nothing; `--rerun` (check) and `--no-cache` (both) force a run; a request made while a covering job runs joins it as at the stage base. f1 built the store and the lookup (`host_verify/submit_recorded.rs`). You wire them into the daemon's submission; f5 wires the session's report, f4 and f6 the tick. A request still asks for a gate job (a Check job with no criterion selection): what the job executes, first run or continued run, is decided inside the job by stage gate-results from the record, so the request and the answer keep their shape. An answer to an unchanged tree executes nothing and returns the recorded results, held outcomes included.

## Files you own

- loom/src/host_verify/submit.rs
- loom/src/host_verify/submit_answer_tests.rs (new)
- loom/src/host_verify/submit_coverage.rs (one doc comment only; step 6)

The main agent wrote into submit.rs, before f1 started, the lines `#[path = "submit_quiet.rs"] pub(crate) mod quiet;` and `#[path = "submit_recorded.rs"] pub(crate) mod recorded;`, and the derived scaffold lines for the two frozen contract files (`submit/recorded_contract_tests.rs`, `submit/autorun_contract_tests.rs`). Keep all four. f1's modules are `crate::host_verify::submit::recorded` and `::quiet`; from submit.rs they are `recorded::...` and `quiet::...`. A child module can read submit.rs's private items.

Read-only, never edited: loom/src/host_verify/submit/recorded_contract_tests.rs (frozen contracts; they call `submit` and f1's `remember_run` and fail until your wiring exists), f1's two modules, wait.rs and wait_state.rs (f5 owns them), wait_report.rs (stage gate-evidence owns it), loom/src/host_verify/mod.rs and history.rs (stage gate-results).

## Read-only context

- f1's `loom/src/host_verify/submit_recorded.rs` (module `submit::recorded`), all `pub(crate)`:
  - `fn note_gate_inputs(work_dir: &Path, record: &JobRecord)`: writes the job file `gate-inputs` for a recordable record; never fails.
  - `fn recorded_answer(work_dir: &Path, request: &SubmitRequest<'_>, now: DateTime<Utc>) -> Option<RecordedAnswer>`: `Some` only for a `Use` request whose kind, selection, HEAD, tree digest and gate inputs equal the recorded run's. `RecordedAnswer { record: JobRecord, result: JobResult, from: RecordedFrom }`; `record` is terminal (`Passed` or `Failed`), carries a fresh id, the request's session and request id, and the source's `submission_order`.
  - `fn persist_recorded_answer(work_dir: &Path, answer: &RecordedAnswer) -> Result<()>`: writes the job file `recorded-from`, copies each criterion log the source result names into the answer's job directory (an outcome whose log is gone is saved with `log: None`), and writes the result; not the current slot.
  - `fn recorded_line(work_dir: &Path, record: &JobRecord) -> Result<Option<String>>`: the "Recorded: nothing ran. ..." line for a job that has a `recorded-from` file.
- `loom/src/host_verify/submit.rs`: `submit_selection` (the `live_current` `else` branch is where a request with no live job queues), `new_record`, `queue`, `persist_queued` (saves the current slot and the job copy, then prunes old job directories), `Selection` (private: `Criteria`, `Contracts`, `AtBase`).
- Every caller of `submit` maps `Submission::Joined(job)` to a settled ticket naming the job: `orchestrator/core/inbox_drain/check.rs::settle_submission` (`"host job <id> joined"`, also used by `inbox_drain/complete.rs`), `host_verify/verdict_complete.rs` (a verdict completion is never recordable), `stage_service/contracts.rs` (freeze, never recordable). Do not add a `Submission` variant: those files belong to other owners.
- The session follows the ticket: `wait_state.rs::find_job` reads the current record when the ledger names its id; `wait.rs::poll` then reads the result; `awaits_application` holds a passed completion until the daemon applies it, which `host_verify/apply_retry.rs::apply_pending` does on the next tick for every terminal job copy without an `applied` marker.
- Retry bounds: `models/stage/retry_bounds.rs::RetryBounds::is_replay` treats an order already in `applied_orders` as a replay, so applying the answer (same order as its source) charges and clears nothing.
- `loom/src/host_verify/tests_wait.rs`: `fixture()`, `Fx`, `result()`, `STAGE` and the request-state setup the wait tests use. `loom/src/host_verify/tests_complete_support.rs`: `Fixture::new(StageType, plan_version)` (git repo, worktree, stage, plan, session), `head()`, `apply(&record)`, `load_stage()`; `STAGE`, `SESSION`.

## What to build

1. submit.rs, `new_record`: after building the record, call `recorded::note_gate_inputs(work_dir, &record)` (f1's function skips contracts and at-base records itself).
2. submit.rs, the request no live job covers. Replace the body of the `let Some(mut current) = live_current(..)? else { .. }` branch with a call to a new private function:

```rust
/// A request no live job covers (decision C2): the recorded result of the
/// same kind and selection on this HEAD, tree and gate inputs answers it as a
/// new terminal job, so nothing runs; anything else queues. A recorded
/// answer is written before it becomes current, as a trial's replacements
/// are, so neither the runner nor the session sees a terminal record without
/// its result.
fn queue_or_answer(
    work_dir: &Path,
    request: &SubmitRequest<'_>,
    selection: Selection<'_>,
    now: DateTime<Utc>,
) -> Result<Submission>
```

   Body: only for `Selection::Criteria`, `if let Some(answer) = recorded_answer(work_dir, request, now)`: `persist_recorded_answer(work_dir, &answer)?`, then `persist_queued(work_dir, &answer.record)?`, a `tracing::info!` with stage, new job id and source job id, and `return Ok(Submission::Joined(answer.record))`. Otherwise `queue(work_dir, request, selection, now).map(Submission::Queued)`. A request that meets a live job keeps the stage base's rules (join, refuse behind a non-check, wait, supersede): never answer it from the record.
3. Update the module doc and the doc of `submit`: a request no live job covers is answered from the recorded result of an unchanged tree, else queued.
4. Declare `#[cfg(test)] #[path = "submit_answer_tests.rs"] mod answer_tests;` beside the two existing test modules. submit.rs stays under 400 lines (332 at eb75f61ec, plus the four lines the main agent wrote); every function under 50.
5. The answer is the one terminal job that is never run: stage gate-results counts it as an answered job through the job file `recorded-from` that `persist_recorded_answer` writes. Do not write any other marker; f6 makes sure it reaches the gate history once.
6. submit_coverage.rs, the doc comment of `covers` (nothing else in the file changes). The kept-pass ledger it names is deleted by stage gate-results. Replace the sentences "A check under the policy `Use` accepts a stored pass, so it may read a kept outcome of a `Use` completion; a `--no-cache` check asks for a run, and only a job at least as strong, which keeps nothing, answers it." with "A check under the policy `Use` accepts a held result, so a `Use` completion that held a passed check answers it; a `--no-cache` or `--rerun` check asks for every check to run, and only a job at least as strong, which holds nothing, answers it." Wrap the lines as rustfmt leaves doc comments (it does not rewrap them); the comment keeps its sentence about a contracts check and a check at the base.

## Tests to write

The plan's integration-verify stage requires `a_full_check_on_an_unchanged_tree_is_answered_without_a_run` by name (its acceptance checks `a_full_check_on_an_unchanged_tree_is_answered_without_a_run ... ok`): the name is pinned there and must not change.

submit_answer_tests.rs (use `tests_complete_support::Fixture::new(StageType::Standard, 2)`; make a source job with `submit`, end it with `store::save_current` and `store::save_result`, then call `recorded::remember_run`):

- `a_full_check_on_an_unchanged_tree_is_answered_without_a_run`: the second submission is `Joined` with a terminal record; no queued job exists; the result is the source's under the new id, outcomes with an origin of `Kept` included, and the job file `recorded-from` exists.
- `a_criterion_check_is_answered_only_by_the_same_selection`: a recorded `--criterion 0` run answers `--criterion 0` and not `--criterion 1` nor a full check; a recorded full check does not answer `--criterion 0`.
- `a_contracts_or_at_base_check_is_never_answered` (`submit_contracts`, `submit_at_base`).
- `a_request_meeting_a_live_job_follows_the_live_rules`: with a live check of the same tree and selection the request joins the live job, not the record.
- `an_answered_completion_charges_no_failed_run`: a `Complete` source that failed is applied with `Fixture::apply` (its order enters `applied_orders`); the answer to a second completion request is applied too; `load_stage().retry.failed_runs` is the same after both applications as after the first. (A daemon check no session joined is the one source applied without recording its order; f5 owns that rule and its tests.)
- `an_answered_passing_completion_is_applied`: the applied answer completes the stage as the source would have (compare with how tests_complete_support applies `passed()`).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_submit
cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::recorded_contract_tests
cargo test --manifest-path loom/Cargo.toml --test host_verification_contracts
cargo test --manifest-path loom/Cargo.toml --test daemon_completion_contracts
rustfmt --edition 2021 --check loom/src/host_verify/submit.rs loom/src/host_verify/submit_answer_tests.rs loom/src/host_verify/submit_coverage.rs
wc -l loom/src/host_verify/submit.rs
```

Run them in the foreground. A test in those targets that fails because it submits the same tree twice and expects the second job to run is a test whose premise C2 changed: report its name and the assertion, and change it only when its subject is the second run itself (give the second request `CachePolicy::Refresh`). Any other failure is yours to fix.

## Traps

- Never answer a request while holding a live job's place: the answer path runs only when `live_current` found nothing, under the same stage lock `submit_selection` already holds. `recorded_answer` itself takes no lock; do not call anything that locks the stage again (`flock` on a second descriptor blocks in the same process).
- Order: job files and result first, then `persist_queued`. The reverse lets the runner or the session read a terminal record with no result (`find_job` then reports a missing result).
- The tree digest is relative to HEAD (host_verify/digest.rs): f1's lookup compares both; do not add a shortcut that compares only one.
- mistakes/gate-pass-reuse-delivery.md, "A State Invalidation Placed Beside Its Consumer Missed Early Exits": the record is keyed by content (HEAD, digest, gate inputs), never invalidated by an event. Add no invalidation call anywhere.
- Every existing `submit` test uses a state root without a stage file: `note_gate_inputs` then writes nothing and `recorded_answer` finds nothing, so those tests keep their behaviour.
- Run tests and builds in the foreground (mistakes/subagent-liveness-and-watch.md, "A Subagent With Its Own Background Job Stayed Recorded as Out").
- The wait side (the `Recorded:` line) is f5's. A test of yours that needs the session's report waits for f5; report it instead.

## Report

Files changed with line counts; each command above and its result; any existing test whose premise changed, with its name and what you did; anything left undone.
