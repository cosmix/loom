Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w8-check-jobs

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Wave 2: starts when w1-decide-lifecycle, w2-decide-checks and w3-attempt-files have returned, in one message with w4-tick-stage, w5-tick-place, w6-executor-request-quiet and w9-live-ports.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP4, DP5 and DP9 for a unit's check, as glue: submit the commands of every entry whose worker has returned as host test jobs, read and judge their results, rerun a failure once when nothing else writes the tree, and give the entry its verdict. The decisions are functions of `units::decide` (workers w1 and w2), the files functions of `units::attempt` (worker w3).

## Files you own

- `loom/src/orchestrator/core/unit_dispatch/check_jobs.rs`, `loom/src/orchestrator/core/unit_dispatch/check_jobs_tests.rs`

## Read first (read-only)

- `skeleton-surface.md` section 1: the `UnitPorts` trait and the signature of `drive_checks` you fill. Sections 2 and 3: `decide::checks`, `decide::ends::{escalation, escalate}`, `attempt::{CheckRun, CheckCommand, CommandResult, MAX_VOID_CONFIRMATIONS, MAX_LOST_RUNS}`.
- `loom/src/orchestrator/core/unit_dispatch/fake_ports.rs` (worker w3): the fake your tests drive.
- `loom/src/units/queue.rs`: `QueueEntry`, `UnitState`, `Verdict`.
- Plan 2's `host_verify::test_jobs` at the stage base: `TestRequest { stage_id, command, dir, timeout_secs, tag, exclusive }` (`dir` is relative to the stage worktree), `TestSubmission { Queued { job_id }, Refused(TestRefusal { kind, reason }) }` with `RefusalKind { Capacity, NotLive, Permanent }` (reached only through the port's `SubmitAnswer`), `host_verify::new_job_id()`, `TestResult` with its `state` (`TestState { Queued, Running, Exited, TimedOut, Refused, Cancelled }`), `exit_code`, `started_at`, `finished_at`, `reason`. `outcome.rs::load_result` answers `Cancelled` for three different things: a job somebody cancelled, a job a daemon restart interrupted, and a job that failed before its command ran (the sandbox, the spawn or the budget), which fails again on every submission.
- `loom/src/git/worktree/checks.rs::stage_worktree_path(stage, repo_root)`.
- `loom/src/verify/criteria/config.rs::DEFAULT_COMMAND_TIMEOUT` (300 s, the acceptance default).
- Worker w4 writes `super::stage_pass::next_brief`, `pub(super) fn next_brief(work_dir: &Path, worktree: &Path, stage_id: &str, entry: &mut QueueEntry, warned: &mut HashSet<String>)`: the attempt brief of an entry that waits again, with its fallback. The main agent wrote its stub, so your call compiles; it panics until w4 has written the body. Report each test that reaches it as not run when w4 is still out.

## The change

`drive_checks(ports, warned, work_dir, stage, repo_root, queue, now)` handles every entry with `state == Ended` and `verdict` `Checking` or `Unconfirmed`. It runs inside the closure of `stage_pass`: no error of one entry leaves it, so an entry whose record cannot be read or written is logged once and left for the next tick, and the others go on.

The directory: `dir = stage.working_dir` or `"."`, and `cwd = <worktree>.join(dir)`. A unit's check runs from the stage's working directory, as the gate's criteria do; the job gets `dir`, and every function of `decide::checks` that takes a directory gets `cwd`.

1. `outstanding` = the commands, over every check run of the stage's entries, with a job id and no result. `room = MAX_STAGE_TEST_JOBS.saturating_sub(outstanding)`.
2. `spans` of the other writers, for the rule that a rerun ran alone:
   - each `attempts` record of the other writer entries with a `started_at`, as `(started_at, Some(ended_at))`;
   - an entry in `Started`, as `(started_at or now, None)`;
   - a native entry in `Admitted`, as `(started_at or now, None)` (its worker may have started before the queue said so);
   - an entry in `Admitted` whose token `ports.claimed_at` reports claimed, as `(claimed_at, None)` (a claimed spawn may already write before its start is bound);
   - an entry in `Ended` with verdict `Checking`, `Unconfirmed` or `Undecided`, as `(started_at, Some(worker_ended_at))` from its check run: its worker wrote until then, it has no attempt record yet, and its own check writes nothing of the tree's sources;
   - when `ports.contract_writer_out(work_dir, stage)` is true, `(DateTime::<Utc>::MIN_UTC, None)`: the stage's contract writer writes test files in the same checkout and is no queue entry, and a half-written contract file fails the build of every unit.
3. For each such entry, a private `drive_one`: load its `CheckRun` (absent: create it as the stage pass does, with `worker_ended_at: now`). For each command with a job id and no result: `ports.load_test`.
   - Queued or running: leave it.
   - Exited or timed out: `JobOutcome { exit_code, timed_out: state == TestState::TimedOut, output: ports.test_log_tail(.., attempt::MAX_RECORD_BYTES as usize), streams: ports.test_streams(..) (an error: warn, None), started_at, finished_at }` (an error reading the log: warn, use the result's own `output`).
     - A first run, or a rerun of the whole command, passed when `decide::checks::passes(criterion, &job)` holds and `decide::checks::adapter_read(command, &cwd, &job)` is not `Classified(RunOutcome::NotSelected)`: a runner that selected no test exits 0 and proves nothing, and the gate fails such a run too. A criterion in map form with an exit code other than 0 is judged by `passes` alone.
     - A rerun submitted with the command's `rerun` (step 5) is judged by `decide::checks::rerun_read(&rerun, &cwd, &job)`: `Passed` passes and `Failed` fails. `Unproven` (a build failure, fewer tests run than the rerun names, unparsed output, the state `TimedOut`) proves nothing about the unit, as the gate's own rerun by name treats it: clear the command's `rerun`, its job id and its result, so that the next quiet tick reruns the criterion's command whole; it is no void rerun and no failure.
     - Else `Failed { attributable: decide::checks::attributable(&job, &spans, now), output_tail: attempt::tail(&job.output, MAX_EXCERPT_BYTES) }`, and on a first failure (`run.confirming` false) `command.rerun = decide::checks::rerun_command(criterion, &cwd, &job)`.
   - Refused: `Refused { reason: result.reason or the state }`.
   - No record (the daemon stopped between storing the id and submitting, or plan 2 pruned the job): clear the job id, so the command is submitted again.
   - Cancelled: clear the job id. Four reasons say that somebody stopped the job, read at 39d8f92d8: `the stage has no live session` (`NO_SESSION`, `test_jobs/drain.rs`), `stage agents taken down` (`TAKEN_DOWN`, `orchestrator/core/event_handler/takedown_jobs.rs`), `daemon stopped` (`DAEMON_STOPPED`, `host_verify/runner.rs`, `pub(crate)`: use it) and the text of `RESTART_DETAIL` (`host_verify/signals.rs`). The other three are private: write them as constants here, each with a comment naming its source, read again at the stage base. With any other reason the command could not run: `run.lost_runs += 1`. At `attempt::MAX_LOST_RUNS` (3) set `run.first_failure = Some(<the reason>)`, save the run and give the entry the verdict `Undecided`: nothing is charged, and the watch shows the session the file with the reason. Without the count a check that cannot run is submitted on every tick for good, and the gate waits for it.
4. Every first failure gets one rerun before it is charged (DP4). An `Unconfirmed` entry is rerun at a quiet tick: no other writer in `Started`, no native one in `Admitted`, no Claude one `Admitted` with a claimed token, and `ports.contract_writer_out` false. Then, when `first_failure` is `None`, set it to the output tail of the first failed command; clear the job id and result of each failed command, set `confirming = true` and the verdict `Checking`. No writer is ever held back for a confirmation. A confirmation run that another writer overlapped comes back `Unconfirmed` through `run_verdict`: it is void (step 6 counts it) and is run again at the next quiet tick, at most `attempt::MAX_VOID_CONFIRMATIONS` (3) times; the entry stays pending meanwhile, so the gate waits and nothing else is held.
5. Submit `decide::checks::to_submit(&run, room)`. For each, in this order: `job_id = Some(host_verify::new_job_id())`, save the run, then `ports.submit_test(work_dir, &job_id, request)`. The id is on disk before the job exists, so a daemon that stops between the two leaves an id with no job, which step 3 clears, and never a job no record names, which would run the command twice. When the run cannot be saved, submit nothing. The request: `TestRequest { stage_id, command: <on a rerun the command of its `rerun` when it is Some, else criterion.command()>, dir, timeout_secs: <the map form's timeout_secs, else DEFAULT_COMMAND_TIMEOUT>, tag: Some("unit <id> attempt <n>"), exclusive: <the criterion's `exclusive` mark; false for the string form> }` (plan 2 honours the mark by giving the job every check slot while its command runs; a rerun keeps its criterion's mark); the answer is the port's `SubmitAnswer`: `Queued` lowers `room`; `Full` clears the job id, so the command is submitted on a later tick, and sets `room` to 0 for this pass; `Refused(reason)` clears the job id and sets the command's result to `Refused { reason }`, which is no failure (DP4), with one warning per (unit, reason) under a key of `warned`; an error is a warning and keeps the id: the next tick finds the job, or no record and submits again.
6. Save the run; then `decide::checks::run_verdict(&run)`. An attempt that wrote until `worker_ended_at` is recorded with that time as its end, never with the verdict's: the record is another unit's span in step 2.
   - `Pending`: nothing.
   - `Passed`: evidence (summary `check passed`, and the refusal reasons when a command was refused), push a `Passed` record with `ended_at: run.worker_ended_at`, verdict `Passed`, add the id to the returned list.
   - `Unconfirmed`: when `run.confirming`, the confirmation was void: `run.void_confirmations += 1`, `run.confirming = false` and save the run. Clearing the mark is what counts a void rerun once: the entry is driven again on every tick until the tree is quiet, with the same failed result in its record, and step 4 sets the mark again when it submits the next rerun; at `attempt::MAX_VOID_CONFIRMATIONS` set the verdict `Undecided` (the state stays `Ended`; no attempt record is pushed and no rung is climbed, so the unit is charged nothing; the check run file keeps `first_failure` and the last failure for the session, which the watch names with exit 8) and add the id to the returned list; otherwise verdict `Unconfirmed`.
   - `OwnFailure(out)`: `conflict = decide::checks::conflicting_unit(&out, &entry.id, queue, stage.working_dir.as_deref())`; evidence with `output_tail: out` and the summary `its check failed`, or, with a conflict, `its check failed and names files of unit <other>: <its owns, comma separated>`, so that the lead engineer's brief names both units (DP9); `escalate(entry, escalation(entry, conflict), evidence, run.worker_ended_at)`; when the entry is `Waiting` again, `stage_pass::next_brief`.

The record of a running check (`checks/<unit>-<attempt>.json`) holds its job ids, so after a daemon restart the first tick reads each job's result from plan 2's store and nothing runs twice.

Every production function stays under 50 lines and the file under 400.

## Tests to write (`check_jobs_tests.rs`)

Use `FakePorts` and a temp work directory holding `.loom/work` and a stage worktree directory; build the `Stage` with `Stage::new` and set `id`, `worktree` and `status` as `stage_executor_tests.rs` does. Fill a queue with `queue::update` and entries from `decide::fill::entry_for`.

- `the_check_is_submitted_as_the_twelve_job_limit_allows`: two entries with eight commands each: twelve submitted on the first tick, four after results arrive.
- `a_check_runs_from_the_stages_working_directory`: `working_dir: Some("web")`: the request's `dir` is `web`; without one it is `.`. Rejects a check that runs at the worktree root.
- `a_passed_check_passes_the_unit_and_a_refused_one_too`.
- `a_run_that_selects_no_test_does_not_pass`: a recognised runner's recorded output of zero tests with exit code 0: `Unconfirmed`, then, after the same rerun, charged. Rejects a unit whose check proves nothing.
- `a_first_failure_alone_is_rerun_before_it_is_charged`: no other writer at any time: the first failing job gives `Unconfirmed` and no attempt record; the next tick submits the rerun; it fails alone: the entry escalates. The same with a rerun that passes: verdict `Passed`, a `Passed` record and no `OwnFailure` (a flaky test charges nobody).
- `a_rerun_by_name_that_cannot_be_judged_falls_back_to_the_whole_command`: a rerun submitted with a `rerun` text exits non-zero with output the adapter reads as a build failure: no failure is recorded, the command's `rerun` is None, and the next quiet tick submits the criterion's own command; the same for a timeout, for exit code 0 with no test selected, and for a rerun of two names whose output shows one passed test. The record is loaded again from disk between submission and result, so the expected count is read from the file.
- `a_rerun_by_name_is_what_is_submitted`: a `rerun` stored on the command: the rerun's `TestRequest.command` is its command, and a run whose output the adapter reads as passed passes it, whatever the criterion's own output assertions would say of a whole run.
- `a_failure_while_another_writer_ran_is_unconfirmed_then_run_again_when_quiet`: another entry `Started` across the job (use the recorded output of a recognised runner, so that a runner-reported failure is shown not to be charged): `Unconfirmed`; that entry ends: the failed command is submitted again with `confirming`; while the confirmation runs, a third entry starts, ends inside its span and goes to `Checking` with no attempt record: the verdict stays `Unconfirmed` and the command is submitted once more at the next quiet tick; that run, alone, fails and escalates. Rejects judging a unit on another unit's half-written file, on a first run or on a confirmation, and a span list that misses a writer whose own check is running.
- `another_units_check_does_not_void_a_rerun`: an entry whose worker ended before the rerun started and whose check passes while the rerun runs: the rerun is final. Rejects a span that lasts until the verdict.
- `a_contract_writer_holds_the_rerun_and_voids_it`: `writer_out` true: an `Unconfirmed` entry is not rerun; false: it is; true again when the rerun's result is read: void. Rejects a unit charged for a half-written contract file.
- `three_void_confirmations_end_the_entry_undecided`: a failure while another writer ran, then three confirmation runs, each with a writer started and ended inside its span: after the third the verdict is `Undecided`, `attempts` holds no `OwnFailure`, the lane and attempt number are unchanged, the check run holds `first_failure` and `void_confirmations == 3`, no fourth job is submitted, and no writer entry was kept from starting at any tick of the scenario. Rejects an unbounded repeat, a hold on writers, and a void confirmation charged to the unit.
- `a_void_rerun_is_counted_once`: one void rerun, then four passes while another writer stays `Started`: `void_confirmations` is 1 after each, the verdict `Unconfirmed` and nothing is submitted; the writer ends: one rerun is submitted. Rejects a count that rises with every tick.
- `an_id_is_stored_before_its_job_is_submitted`: a wrapper whose `submit_test` loads the check run from disk: it holds the id it was given; a `submit_test` that errs after that, then a pass whose `load_test` finds the job: no second submission; one whose `load_test` answers None: one new submission. Rejects a job no record names.
- `an_output_assertion_reads_the_streams`: a map check with `stderr_empty: true` whose job has streams `("", "warning")` and exit code 0 does not pass. Rejects a judge of the mixed log.
- `a_check_that_cannot_run_ends_undecided_with_its_reason`: `load_test` answers `Cancelled` with the reason `cannot start verify-host: ..` three times: three submissions, then `Undecided` with `first_failure` holding the reason, no `OwnFailure`. The same three answers with the reason `stage agents taken down`: a fourth submission and no verdict.
- `a_failure_naming_another_units_file_becomes_a_lead_entry`, whose evidence summary names the other unit.
- `job_ids_survive_a_restart`: submit, drop every in-memory value, run `drive_checks` again with the same fake results: no second submission, the verdict read from the stored job.
- `a_full_answer_is_retried_next_tick` and `a_refusal_at_submission_is_a_refused_command`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::check_jobs
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch/check_jobs.rs loom/src/orchestrator/core/unit_dispatch/check_jobs_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch/check_jobs.rs
```

## Traps

- No production file outside `commands` and `cli` may import `crate::commands` (`loom/tests/layering_contracts.rs`).
- Every call into plan 2's test lane goes through `ports`.
- Nothing here waits for a count or a delay: the only wait you add is the confirmation of an unconfirmed check.
- Keep every write of the queue inside the queue value you were given; `stage_pass` saves it.

## Report

Files changed with line counts; the commands and their results; plan 2's names and the three reason texts as you bound them; lines added and deleted outside tests.
