Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w4-tick-stage

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Wave 2: starts when w1-decide-lifecycle, w2-decide-checks and w3-attempt-files have returned, in one message with w5-tick-place and w6-executor-request-quiet.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) do not exist at 62beb743c: read them at the stage base. Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP2 (the part before placement), DP3, DP4, DP5, DP6, DP7 and DP9 as glue: for one executing daemon-run stage, read the holds, bind starts, read throttle rows, settle ended workers, drive checks, escalate and queue exceptions, queue reviews and list stray paths, in one write of the queue. Every decision is a function of `units::decide` (workers w1 and w2) and every file a function of `units::attempt` (worker w3); you call them and apply what they return.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch/stage_pass.rs`, `loom/src/orchestrator/core/unit_dispatch/stage_pass_tests.rs`
- `loom/src/orchestrator/core/unit_dispatch/check_jobs.rs`, `loom/src/orchestrator/core/unit_dispatch/check_jobs_tests.rs`

## Read first (read-only)

- `skeleton-surface.md` section 1: `UnitTickState`, the `UnitPorts` trait, `StagePassReport`, and the signatures of `stage_pass` and `drive_checks` you fill. Section 2 and 3: `units::decide` and `units::attempt`.
- `loom/src/orchestrator/core/unit_dispatch/fake_ports.rs` (worker w3): the fake your tests drive.
- `loom/src/units/queue.rs`: `update(work_dir, stage_id, f)` (locks, loads, runs `f`, saves), `QueueEntry`, `Worker` (`Claude`, `Native`, `Unbound`).
- `loom/src/units/bind.rs`: `BindReport { bindings, give_backs, unbound, unread_rows, ended }`, `ClaudeEnd`.
- `loom/src/fs/stage_admission.rs::lock_for_daemon` (waits at most 250 ms, then errors).
- `loom/src/git/worktree/checks.rs::stage_worktree_path(stage, repo_root)`.
- Plan 2's `host_verify::test_jobs::{TestRequest, TestSubmission, TestResult}` at the stage base: `TestRequest { stage_id, command, dir, timeout_secs, tag, exclusive }`, `TestSubmission { Queued { job_id }, Refused(TestRefusal { kind, reason }) }` with `RefusalKind { Capacity, NotLive, Permanent }` (reached only through the port's `SubmitAnswer`), `TestResult` with its `state` (`TestState { Queued, Running, Exited, TimedOut, Refused, Cancelled }`), `exit_code`, `started_at`, `finished_at`, `reason`.
- `loom/src/verify/criteria/config.rs::DEFAULT_COMMAND_TIMEOUT` (300 s, the acceptance default).

## The change

### stage_pass.rs

`stage_pass(ports, state, work_dir, repo_root, stage, session_id, now)`:

1. Take `lock_for_daemon(work_dir, &stage.id)` and hold it for the whole pass. On error return it with context: the caller logs it and the stage is passed over this tick. Every write of a stage's queue happens under this lock, so `loom stage reset` and `loom stage retry`, which drop the queue under the same lock, never race a pass. The lock order is always stage admission, then queue; never the reverse.
2. Before the write, outside the closure: `held = ports.held_units(..)` (an error: log once per stage under `state.warned` and keep the flags the queue has), `worktree = stage_worktree_path(stage, repo_root)?`.
3. In one `queue::update(work_dir, &stage.id, |queue| ..)`, in this order. The order matters: a hold read now applies to this tick's placement; a start is bound before its end is read; a throttle row is read before the end it marks is sorted; an end is settled before its check is driven; a check's verdict comes before escalation; escalation before reviews, so a unit that failed queues no review; all of it before placement, which runs over every stage at once.
   1. `decide::ready::apply_held(queue, &held)`.
   2. Bind: `report = ports.bind_starts(work_dir, &stage.id, session_id, queue, now)` (an error: warn once, use `BindReport::default()`); `ports.apply_report(queue, &report)`; `ports.give_back` for each of `report.give_backs` (warn on error); one `tracing::warn!` per `report.unread_rows` naming the stage and the agent id.
   3. Claude rows: for each entry in `Started` with `Worker::Claude { agent_id }`: `ports.claude_worker(..)` (None: skip), then `ports.claude_rows(&worker, agent_id, offset)` with the offset of `state.claude_offsets[(stage, agent)]` (0 when absent). Store the returned offset; push each signal into the report's `signals`; keep the newest signal time in `state.claude_marks`. An error: warn once and keep the offset (stage throttle-signals' rule).
   4. Settle (a private function per kind, each under 50 lines). Claude: for each `(unit_id, end)` of `report.ended`: `throttled` is true when the entry's worker is `Claude { agent_id }` and `state.claude_marks` holds a time at or after `entry.started_at` (an `Unbound` worker has no transcript and is never marked); `end = decide::ends::claude_end(&end, throttled)`. Native (for each native end of any kind, call `crate::native_worker::subagent_probe::audit_unit(work_dir, &stage.id, &entry.id)` once before settling: it voids a provider's passing probe record when the unit's provider wrote records that no reported subagent accounts for (NS2), is inert in this worktree and returns nothing): for each entry in `Started` with `Worker::Native { invocation_id }`: `ports.native_unit(..)`; `Ok(None)` (the record is gone) is `WorkerEnd::Requeue(AttemptEnd::Lost, "its native record is gone")`; an error is skipped this tick with a warning; else `decide::ends::native_end(&state, cancel.as_ref(), entry.started_at)`, None meaning still running. For every end: record `(entry.lane.provider(), entry.started_at)` in the report's `ended` when `decide::ends::returned(&end)` (before `settle` clears `started_at`). Unless the end is `Succeeded` with a check to run, write the attempt's evidence first with `attempt::save_evidence`: `Evidence { attempt, lane, end, summary: <the end's text>, report_tail: ports.report_tail(..), output_tail: <the end's text for an own failure> }`, and pass its path to `settle`. Then `settle`, and act on its answer: `ToCheck`: save an empty `CheckRun` (one `CheckCommand` per criterion, `confirming: false`) with `attempt::save_check_run`; `Requeued`: `entry.brief = attempt::write_attempt_brief(work_dir, &worktree, &stage.id, entry)` (as a string); `OwnFailure(text)`: `escalate(entry, escalation(entry, None), evidence, now)`, then, when the entry is `Waiting` again, write its attempt brief; `Passed`: remember the id for the reviews.
   5. Stray paths: when any writer entry ended in this pass, `decide::reviews::stray_paths(queue, &ports.changed_paths(work_dir, stage)?)` and `attempt::save_stray` (an error: warn once, go on).
   6. `check_jobs::drive_checks(ports, &mut state.warned, work_dir, stage, repo_root, queue, now)`: add the ids it returns to the passed ids.
   7. Reviews: for each passed writer id, in queue order: `due = ports.due_files(work_dir, stage)` (read once per pass; an error: warn once and queue no scoped review this pass); `decide::reviews::scoped_review(queue, entry, &due)`; when Some, write its brief with `attempt::write_review_brief` (`unit_id`, `scope`, and for a native entry `family: ports.family_record(work_dir, stage, &entry.id, &changed)`, with `changed` the stage's changed paths the unit owns by `decide::reviews::owned`. The operator's condition for native subagents is that a Claude reviewer knows and reviews what they wrote: the family record goes into the brief whenever the port returns one, the scope holds every due path the unit owns, whoever of its family wrote it, and a path a child changed outside every unit's `owns` is a stray path of the unscoped review), set `brief` and `plan_brief` to the path and push it. Then `decide::reviews::unscoped_review(queue)`: when Some, write its brief with `stray: attempt::load_stray(..)`, push it and set `queue.unscoped_review_queued = true`.
   8. `decide::ready::note_drained(queue, now)`.
4. Return the report.

The family section of a native unit's review brief comes whole from `native_worker::index::family_record` (stage native-subagents), which says when the provider reported the children incompletely.

### check_jobs.rs

`drive_checks(ports, warned, work_dir, stage, repo_root, queue, now)` handles every entry with `state == Ended` and `verdict` `Checking` or `Unconfirmed`:

1. `outstanding` = the commands, over every check run of the stage's entries, with a job id and no result. `room = MAX_STAGE_TEST_JOBS.saturating_sub(outstanding)`.
2. `spans` of the other writer entries, for the attributable rule: each of their `attempts` records with a `started_at`, as `(started_at, Some(ended_at))`; an entry in `Started` as `(started_at or now, None)`; an entry in `Admitted` whose token `ports.claimed_at` reports claimed, as `(claimed_at, None)` (a claimed spawn may already write before its start is bound).
3. For each such entry, a private `drive_one`: load its `CheckRun` (absent: create it as in the stage pass). For each command with a job id and no result: `ports.load_test`. Queued or running: leave it. Exited or timed out: `JobOutcome { exit_code, timed_out: state == TestState::TimedOut, output: ports.test_log_tail(.., attempt::MAX_RECORD_BYTES as usize)?, started_at, finished_at }`; the command passed when `decide::checks::passes(criterion, &job)` holds, or, for a rerun submitted with the command's `rerun` text (step 5), when the exit code is 0 and the state is `Exited`: `CommandResult::Passed`. A rerun by name that did not pass and that the adapter cannot judge as failed tests (`decide::checks::adapter_read` is not `Classified(RunOutcome::Failed)`: a build failure, nothing selected, unparsed output, or the state `TimedOut`) proves nothing about the unit, as the gate's own rerun by name treats it: clear the command's `rerun`, its job id and its result, so that the next quiet tick reruns the criterion's command whole; it is no void rerun and no failure. Else `Failed { attributable: decide::checks::attributable(&job, &other_spans, now), output_tail: attempt::tail(&job.output, MAX_EXCERPT_BYTES) }`, and on a first failure (`run.confirming` false) `command.rerun = decide::checks::rerun_command(criterion, &worktree, &job)`. Refused: `Refused { reason: result.reason or the state }`. Cancelled, or no record (a daemon restart lost it, or plan 2 pruned it): clear the job id, so the command is submitted again; it is no failure.
4. Every first failure gets one rerun before it is charged (DP4). An `Unconfirmed` entry with no other writer in `Started` and none `Admitted` with a claimed token: when `first_failure` is `None`, set it to the output tail of the first failed command; clear the job id and result of each failed command, set `confirming = true` and the verdict `Checking` (DP4: once more at the first quiet tick). No writer is ever held back for a confirmation. A confirmation run that another writer overlapped comes back `Unconfirmed` through `run_verdict`: it is void (step 6 counts it) and is run again at the next quiet tick, at most `attempt::MAX_VOID_CONFIRMATIONS` (3) times; the entry stays pending meanwhile, so the gate waits and nothing else is held.
5. Submit `decide::checks::to_submit(&run, room)`: `TestRequest { stage_id, command: <on a rerun the command's `rerun` text when it is Some, else criterion.command()>, dir: ".", timeout_secs: <the map form's timeout_secs, else DEFAULT_COMMAND_TIMEOUT>, tag: Some("unit <id> attempt <n>"), exclusive: <the criterion's `exclusive` mark; false for the string form> }` (plan 2 honours the mark by giving the job every check slot while its command runs; a rerun keeps its criterion's mark); the answer is the port's `SubmitAnswer`: `Queued { job_id }` stores the id and lowers `room`; `Full` leaves the command unsubmitted for the next tick and sets `room` to 0 for this pass; `Refused(reason)` sets the command's result to `Refused { reason }`, which is no failure (DP4), with one warning per (unit, reason) under a key of `warned`.
6. Save the run; then `decide::checks::run_verdict(&run)`: `Pending`: nothing. `Passed`: evidence (summary `check passed`, and the refusal reasons when a command was refused), push a `Passed` record, verdict `Passed`, add the id to the returned list. `Unconfirmed`: when `run.confirming`, the confirmation was void: `run.void_confirmations += 1` and save the run; at `attempt::MAX_VOID_CONFIRMATIONS` set the verdict `Undecided` (the state stays `Ended`; no attempt record is pushed and no rung is climbed, so the unit is charged nothing; the check run file keeps `first_failure` and the last failure for the session, which the watch names with exit 8) and add the id to the returned list; otherwise verdict `Unconfirmed`. `OwnFailure(out)`: evidence with `output_tail: out`; `conflict = decide::checks::conflicting_unit(&out, &entry.id, queue)`; `escalate(entry, escalation(entry, conflict), evidence, now)`; when the entry is `Waiting` again, write its attempt brief.


The record of a running check (`checks/<unit>-<attempt>.json`) holds its job ids, so after a daemon restart the first tick reads each job's result from plan 2's store and nothing runs twice.

## Tests to write

Use `FakePorts` and a temp work directory holding `.loom/work` and a stage worktree directory; build the `Stage` with `Stage::new` and set `id`, `worktree` and `status` as `stage_executor_tests.rs` does. Fill a queue with `queue::update` and entries from `decide::fill::entry_for` (plan 3's `UnitSpec`).

`stage_pass_tests.rs`:

- `a_bound_start_moves_its_entry_to_started` and `a_give_back_is_passed_on`.
- `an_unbound_entry_that_ended_settles_as_a_returned_worker`: `report.unbound` then `report.ended` with `Returned` for it: verdict `Checking` (with a check).
- `a_held_entry_is_flagged_and_released_on_the_next_tick`.
- `a_native_success_with_a_check_goes_to_checking` and `without_one_passes_and_queues_its_review` (due files set: one `review-1` entry with the unit's files and a brief file).
- `an_own_failure_is_queued_one_rung_up_with_its_evidence`: native `Failed` on `codex terra`: `Waiting` on `codex sol`, attempt 2, `brief` the attempt brief, which holds the report tail of `FakePorts.reports`. One case per rung of the three ladders, driven through the pass. Rejects a pass that settles without escalating.
- `an_attempt_ended_by_a_throttle_is_queued_on_the_same_rung`: a native unit with `throttle: Some((t, false))`, and a Claude worker whose transcript row was read on the same tick as its `Failed` end. Rejects a pass that reads rows after settling.
- `a_top_rung_failure_queues_the_exception`: `opus` fails: kind `Lead`, agent `loom-senior-software-engineer`, effort `high`.
- `a_daemon_stop_requeues_without_a_clean_end`: the report's `ended` is empty for it.
- `a_lost_record_is_requeued`.
- `the_unscoped_review_is_queued_once_with_the_stray_paths`: two writers passed, `changed` holds a path neither owns: one `review-final` entry whose brief names that path; a second pass queues none.
- `a_stage_whose_lock_is_held_is_passed_over`: hold `crate::fs::stage_admission::lock` in the test: `stage_pass` errors and the queue file is unchanged.

`check_jobs_tests.rs`:

- `the_check_is_submitted_as_the_twelve_job_limit_allows`: two entries with eight commands each: twelve submitted on the first tick, four after results arrive.
- `a_passed_check_passes_the_unit_and_a_refused_one_too`.
- `a_first_failure_alone_is_rerun_before_it_is_charged`: no other writer at any time: the first failing job gives `Unconfirmed` and no attempt record; the next tick submits the rerun; it fails alone: the entry escalates. The same with a rerun that passes: verdict `Passed`, a `Passed` record and no `OwnFailure` (a flaky test charges nobody).
- `a_rerun_by_name_that_cannot_be_judged_falls_back_to_the_whole_command`: a rerun submitted with a `rerun` text exits non-zero with output the adapter reads as a build failure: no failure is recorded, the command's `rerun` is None, and the next quiet tick submits the criterion's own command; the same for a timeout.
- `a_rerun_by_name_is_what_is_submitted`: a fake `rerun_command` result stored on the command: the rerun's `TestRequest.command` is that text, and exit code 0 passes it whatever the criterion's own output assertions would say of a whole run.
- `a_failure_while_another_writer_ran_is_unconfirmed_then_run_again_when_quiet`: another entry `Started` across the job (use the recorded output of a recognised runner, so that a runner-reported failure is shown not to be charged): `Unconfirmed`; that entry ends: the failed command is submitted again with `confirming`; while the confirmation runs, a third entry starts and ends inside its span: the verdict stays `Unconfirmed` and the command is submitted once more at the next quiet tick; that run, alone, fails and escalates. Rejects judging a unit on another unit's half-written file, on a first run or on a confirmation.
- `three_void_confirmations_end_the_entry_undecided`: a failure while another writer ran, then three confirmation runs, each with a writer started and ended inside its span: after the third the verdict is `Undecided`, `attempts` holds no `OwnFailure`, the lane and attempt number are unchanged, the check run holds `first_failure` and `void_confirmations == 3`, no fourth job is submitted, and no writer entry was kept from starting at any tick of the scenario. Rejects an unbounded repeat, a hold on writers, and a void confirmation charged to the unit.
- `a_failure_naming_another_units_file_becomes_a_lead_entry`.
- `job_ids_survive_a_restart`: submit, drop every in-memory value, run `drive_checks` again with the same fake results: no second submission, the verdict read from the stored job.
- `a_cancelled_job_is_submitted_again`, `a_full_answer_is_retried_next_tick` and `a_refusal_at_submission_is_a_refused_command`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::stage_pass
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::check_jobs
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch/stage_pass.rs loom/src/orchestrator/core/unit_dispatch/check_jobs.rs loom/src/orchestrator/core/unit_dispatch/stage_pass_tests.rs loom/src/orchestrator/core/unit_dispatch/check_jobs_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch/stage_pass.rs loom/src/orchestrator/core/unit_dispatch/check_jobs.rs
```

## Traps

- No production file outside `commands` and `cli` may import `crate::commands` (`loom/tests/layering_contracts.rs`).
- Every call into another stage's or an earlier plan's behaviour goes through `ports`; a direct call reaches a stub in this worktree.
- The tick is the one writer of the queue, on the daemon's one thread; keep every write inside the one `queue::update` of the pass.
- A restart loses `UnitTickState`: nothing in it may be the only record of a unit's state. Offsets restart at 0 and a throttle row read twice is harmless (it carries its own time).
- Nothing here waits for a count or a delay: the only wait you add is the confirmation of an unconfirmed check.

## Report

Files changed with line counts; the commands and their results; plan 2's names as you bound them;  lines added and deleted outside tests.
