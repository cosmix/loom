Read doc/plans/briefs/tail-and-shape/common.md first.

# gate-autorun / f5-recorded-line

Lane: agy helium (gemini-helium), effort high, about 25 minutes. Queued with `--after codex:f1-gate-foundation` in the same message as f1, f2, f3, f4 and f6, so you start when f1-gate-foundation returns. You write the first implementation; a Claude worker fixes any failing test or finding afterwards.

## Problem

Decision C2: a request answered from the recorded result prints a `Recorded:` line after the report, and the failed-run budget treats the first answer to a daemon check no session joined as that session's check (decision C1). f1 built `submit::recorded::recorded_line`; f3 makes `submit` answer. You wire the line into the session's wait and add the budget rule. A held outcome in the answer prints as stage gate-evidence's report prints any outcome origin; you change none of that.

## Files you own

- loom/src/host_verify/wait.rs
- loom/src/host_verify/wait_state.rs
- loom/src/host_verify/tests_wait_recorded.rs (new)
- loom/src/host_verify/churn.rs (one rule in `charge_check`; it is declared inside host_verify/apply.rs, which you do not edit)
- loom/src/host_verify/churn_tests.rs (new tests only; keep every existing test)

Read-only, never edited: f1's modules, loom/src/host_verify/submit.rs (f3), wait_report.rs (stage gate-evidence owns it and runs beside you), mod.rs and history.rs (stage gate-results), the frozen contract files under loom/src/host_verify/submit/.

## Read-only context

- f1's `submit::recorded::recorded_line(work_dir: &Path, record: &JobRecord) -> Result<Option<String>>`: the "Recorded: nothing ran. ..." line for a job that has a `recorded-from` file; `recorded_answer` and `persist_recorded_answer` build and write an answer; `submit::quiet::requested_only_by_autorun(&JobRecord) -> bool` (a Check every request of which is the daemon's, any state).
- The session follows the ticket: `wait_state.rs::find_job` reads the current record when the ledger names its id; `wait.rs::poll` then reads the result; `awaits_application` holds a passed completion until the daemon applies it.
- `loom/src/host_verify/churn.rs::charge_check(work_dir, record) -> Result<Applied>`: applies a failed Check to the stage's failed-run budget (`RetryBounds::record_failed_run`, which also records the job's `submission_order` in `applied_orders`); called from `host_verify/apply.rs::apply_finished`. churn_tests.rs shows the fixture: `tests_complete_support::Fixture::finished(kind, state, &[(label, passed)])` saves a result and returns the record, `fx.apply(&record)` applies it, `fx.load_stage().retry` reads the budget.
- `models/stage/retry_bounds.rs::RetryBounds::is_replay` treats an order already in `applied_orders` as a replay.

## What to build

1. wait.rs extraction first (394 lines at eb75f61ec, cap 400): move the private functions `state_matches` and `awaits_application` unchanged into wait_state.rs as `pub(super) fn` and import them in wait.rs. Leave every `pub` item of wait.rs where it is: `TicketSink`, `release`, `pending_request_id`, `freeze_choices_path`, `budget_for` and `exit_code` are imported by name from other modules. Do not touch the imports from `wait_report` (gate-evidence keeps those names at those paths).
2. wait.rs `drive`: after the final `report(site, &head, &outcome, out)?;` (not the freeze branch), when the outcome is `WaitOutcome::Finished(record, _)` and `recorded_line(site.work_dir, record)` returns `Ok(Some(line))`, write the line. An error reading the marker prints nothing: the report already holds the result. A passed completion is reported by its caller after the daemon applies it, so it gets no line; say so in a comment. Declare `#[cfg(test)] #[path = "tests_wait_recorded.rs"] mod recorded_tests;` beside `freeze_tests`.
3. churn.rs, decision C1's budget rule. In `charge_check`, right after the `record.at_base` early return, add: when `requested_only_by_autorun(record)`, return `Ok(Applied::Ignored(UNJOINED_AUTORUN.into()))` with the private constant `UNJOINED_AUTORUN = "a check the daemon started and no session joined is not counted"`. It returns before `record_failed_run`, so the job's `submission_order` is not recorded in `applied_orders`: when the session later reads that failure, the answer f3 builds carries the same order and a new id, is not a replay, and is charged once as the session's check; a further answer is a replay. A daemon check a session joined (its `requests` hold a session request id) is charged as at the stage base. Doc comment on the rule: why (the daemon starts a gate job at every quiet point; a failure no session asked for or read must not park the stage) and the consequence above. Nothing else in churn.rs changes.

## Tests to write

The plan's integration-verify stage requires `a_recorded_answer_prints_the_recorded_line_after_the_report` by name (its acceptance checks `a_recorded_answer_prints_the_recorded_line_after_the_report ... ok`): the name is pinned there and must not change.

tests_wait_recorded.rs. Build the answered job by hand, so these tests need none of f3's wiring: a source job ended with `store::save_current` and `store::save_result`, `submit::recorded::remember_run`, then `recorded_answer`, `persist_recorded_answer` and `store::save_current` of the answer record, as `tests_wait.rs` does for a fresh job (`fixture()`, `Fx`, `result()`, `STAGE`).

- `a_recorded_answer_prints_the_recorded_line_after_the_report`: the first line is `Host job: failed` as for a fresh job, and a later line starts `Recorded: nothing ran.` and names the source job and `--rerun`.
- `a_fresh_result_prints_no_recorded_line`.
- `a_recorded_failure_prints_the_acceptance_excerpt_of_its_source`: a source check whose failed `acceptance-0` outcome names a log written with `store::save_criterion_log` (a few distinctive lines); the session's report of the answer holds those lines under `output (full log: <path>)`, and that path is inside the answer's job directory and exists. This rejects an answer whose report loses the excerpt and names a log file that does not exist.

churn_tests.rs (set `record.requests` on the record `fx.finished(JobKind::Check, JobState::Failed, &[("acceptance-0", false)])` returns before `fx.apply`):

- `an_unjoined_daemon_check_that_fails_is_not_charged`: requests `["autorun-1"]`; after `fx.apply` the applied marker names the reason, `retry.failed_runs_job` is `None` and `retry.applied_orders` does not hold the record's `submission_order`.
- `a_daemon_check_a_session_joined_is_charged`: requests `["autorun-1", "r1"]`; after `fx.apply`, `retry.failed_runs_job` names the job and `applied_orders` holds its order.
- `the_first_answer_to_an_unjoined_daemon_failure_is_charged_once`: apply the unjoined failure; then build the answer by hand (a clone with a new id from `new_job_id()`, the same `submission_order`, requests `["r2"]`, its result saved under the new id) and apply it: it is charged (`failed_runs_job` names it); a second hand-built answer with the same order is a replay and changes nothing.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_wait
cargo test --manifest-path loom/Cargo.toml --lib host_verify::wait
cargo test --manifest-path loom/Cargo.toml --lib host_verify::apply
rustfmt --edition 2021 --check loom/src/host_verify/wait.rs loom/src/host_verify/wait_state.rs loom/src/host_verify/tests_wait_recorded.rs loom/src/host_verify/churn.rs loom/src/host_verify/churn_tests.rs
wc -l loom/src/host_verify/wait.rs loom/src/host_verify/wait_state.rs
```

Run them in the foreground. A test in those targets whose premise changed because a request now returns a recorded answer: report its name and the assertion.

## Traps

- Do not edit `wait_report.rs` imports or names; gate-evidence keeps them.
- Run tests in the foreground.
- The unjoined rule reads `requested_only_by_autorun`, which f1 writes: it is a Check whose every request id starts with `autorun-`.

## Report

Files changed with line counts; each command above and its result; any existing test whose premise changed; anything left undone.
