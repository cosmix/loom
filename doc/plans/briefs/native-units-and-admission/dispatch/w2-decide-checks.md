Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w2-decide-checks

Lane: codex terra, effort high; common.md rule 13 binds you, about 30 minutes. Wave 1: starts in one message with w1-decide-lifecycle, w3-attempt-files, w7-session-hold and w10-check-streams.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP4, DP6 and the conflict case of DP9 as pure functions: whether a unit's check command passed, whether a failure is the unit's own, the verdict of a whole check run, which other unit a failing output names, which review entries are due, and which changed paths no unit owns. The tick (workers w4 and w8) runs the jobs and calls these.

## Files you own

- `loom/src/units/decide/checks.rs`, `loom/src/units/decide/checks_tests.rs`
- `loom/src/units/decide/reviews.rs`, `loom/src/units/decide/reviews_tests.rs`

The skeleton created the production files with the signatures of `skeleton-surface.md` section 2; replace the stubs, keep the signatures.

## Read first (read-only)

- `loom/src/verify/criteria/assertions.rs`: `AssertionSpec` and `evaluate(spec, result) -> Evaluation` (`passed`), the one judge every command surface shares. The pattern to copy is `loom/src/verify/goal_backward/truths.rs::verify_truth_checks`, which builds an `AssertionSpec` from a `TruthCheck`.
- `loom/src/verify/criteria/result.rs`: `CriterionResult::new(command, success, stdout, stderr, exit_code, duration, timed_out)` (sets `output_complete: true`).
- `loom/src/models/stage/checks.rs`: `AcceptanceCriterion { Simple(String), Extended(TruthCheck) }`, `command()`, `TruthCheck { command, stdout_contains, stdout_not_contains, stderr_empty, exit_code, timeout_secs, .. }`.
- `loom/src/testrun/recognize.rs::located_invocations(command, cwd)`, `loom/src/testrun/registry.rs::all()`, the trait `TestRunnerAdapter` (`recognizes(&argv)`, `parse(&RunOutput)`) and `testrun::classify(&RunSummary, exit_code) -> RunOutcome` (`Passed`, `Failed`, `BuildFailed`, `NotSelected`, `Unparsed`) in `loom/src/testrun/mod.rs` and `outcome.rs`.
- `loom/src/units/attempt.rs` (skeleton types, real): `CheckRun { unit_id, attempt, commands, confirming, .. }`, `CheckCommand { job_id, result, rerun }`, `Rerun { command, expected }`, `CommandResult { Passed, Refused { reason }, Failed { attributable, output_tail } }`.
- `loom/src/units/queue.rs`: `QueueEntry`, `UnitQueue`, `is_writer`; `loom/src/units/decide/ready.rs::exhausted_writer` (worker w1; call it, its stub panics until w1 is done, so run your `unscoped_review` tests last).
- `loom/src/verify/review/gate.rs::REVIEWER_AGENT_TYPE` (`"loom-code-reviewer"`, `pub(crate)`).

## The change

### checks.rs

- `passes(criterion, job)`: `(stdout, stderr)` are the job's `streams`. Without streams, a criterion that asserts on output (`stdout_contains`, `stdout_not_contains` or `stderr_empty`) does not hold, and any other is judged with both empty. Build `CriterionResult::new(criterion.command().into(), false, stdout, stderr, job.exit_code, Duration::ZERO, job.timed_out)`. `Simple` → `AssertionSpec { expected_exit: 0, ..Default::default() }`; `Extended(check)` → `expected_exit: check.exit_code.unwrap_or(0)`, `stdout_contains`, `stdout_not_contains`, `stderr_empty: check.stderr_empty == Some(true)`. Return `evaluate(..).passed`. Never judge an assertion on `job.output`: it mixes the streams under headings and is an end of the log. Doc comment: a unit check in map form is judged by the assertions the gate uses, on the streams the gate would read. The gate's guard against a run that selected no test is not in `evaluate`: worker w8 applies it with `adapter_read`.
- `adapter_read(command, cwd, job)`: `cwd` is the directory the command runs in, the stage's working directory inside its worktree. `located_invocations(command, cwd)`; unless it holds exactly one invocation, `AdapterRead::None`. The adapter is the first of `registry::all()` whose `recognizes(&argv)` holds; none gives `None`. Else `Classified(classify(&adapter.parse(&out), job.exit_code))`, with `out` from one private helper `run_output(job)` that every adapter call of this file uses: the two streams when the job kept them, else `job.output` as stdout and an empty stderr. A command no adapter recognises is `None` for every language. Worker w8 reads it to see whether a run that passed selected no test (`NotSelected`).
- `rerun_command(criterion, cwd, job)` (ruled on 2026-12-20: before a failure is charged, the failed tests are run once more by name). None unless the criterion is `Simple`, or `Extended` with exit code 0 (or unset) and no `stdout_contains`, `stdout_not_contains` or `stderr_empty`. Then the two public functions plan 1 leaves in `loom/src/testrun/rerun.rs` (module `crate::testrun::rerun`), as its keeper pinned them on 2026-12-20: `pub fn sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation>` with `pub struct SoleInvocation { pub dir: PathBuf, pub argv: Vec<String>, pub adapter: &'static dyn TestRunnerAdapter }` (Some only for one plain invocation of a runner an adapter recognises), and `pub fn narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String>` (it calls the adapter's `failed_only_argv`, joins the words with shell quoting and prefixes the directory change; None when the adapter declines or the directory lies outside `cwd`). So: `sole = sole_runner_invocation(criterion.command(), cwd)?`; `out = run_output(job)`; None unless `classify(&sole.adapter.parse(&out), job.exit_code)` is `Failed`; `names = sole.adapter.failed_tests(&out)?` (plan 2's method); None unless `sole.adapter.names_every_failure(&sole.argv, &out, &names)`; None when `names` is empty or longer than `host_verify::results::FAILED_TEST_CAP`; `command = narrowed_command(&sole, cwd, &names)?`; the answer is `Rerun { command, expected: sole.adapter.counted_tests(&names) as u64 }`. These are the gate's rules (`accounted` in `child_rerun.rs`, `rerun_for` in `results.rs`): a list is never cut, because a rerun of some failed tests that passes says nothing of the rest, and a runner that stops at its first failing target names only that target's failures. Write no quoting and no per-runner rule of your own: the rules in `rerun_argv.rs` are private to `testrun`, and the trait method reaches every adapter. The gate's own caller (`run_by_name` in `loom/src/host_verify/child_rerun.rs`) is private and not yours to call. A criterion with output assertions is rerun whole, which is stricter than the gate (it narrows such a criterion and drops its patterns) and needs no second rule here. If a name differs at the stage base, return None always and report it.
- `rerun_read(rerun, cwd, job)`, the gate's rule for a rerun by name (`run_by_name` in `child_rerun.rs`): `Unproven` when the job timed out or `sole_runner_invocation(&rerun.command, cwd)` is None. With `out = run_output(job)` and `summary = adapter.parse(&out)`: `classify` gives `Passed`, the exit code is 0 and `summary.executed >= Some(rerun.expected)`: `Passed`; `classify` gives `Failed`: `Failed`; everything else, fewer tests than expected included: `Unproven`. A pass of one test out of two says nothing of the other.
- `attributable(job, others, now)`: the job ran alone. No adapter enters it: a runner that reports failed tests while another writer was started proves nothing about whose failure it is. With `start = job.started_at` (None: false, nothing proves the run was alone) and `end = job.finished_at.unwrap_or(now)`: true when no `(s, e)` of `others` has `s < end && e.map_or(true, |e| e > start)`.
- `to_submit(run, room)`: indices of commands with `job_id` and `result` both None, in order, at most `room`.
- `run_verdict(run)`, first rule that applies:
  1. a command without a result: `Pending`;
  2. no `Failed` command: `Passed` (a `Refused` command is no failure);
  3. `run.confirming` is false: `Unconfirmed`. A failure is never charged on its first showing, alone or not: it gets one rerun;
  4. a rerun (`confirming`) in which some `Failed` has `attributable: false`: `Unconfirmed`. Another writer overlapped the rerun, so it is void and is run again at the next quiet tick. This function stays pure; the tick counts each void rerun once, clears `confirming` with the count, and ends the entry `Undecided` at the third (worker w8, `MAX_VOID_CONFIRMATIONS`);
  5. else `OwnFailure(<output_tail of the first failed command>)`: the rerun failed alone.
- `names_path(text, path)`: strip a leading `./` and trailing `/` from `path`; empty is false. True when some occurrence of `path` in `text` has, before it, the start or a character that is not ASCII alphanumeric, `_`, `-` or `.` (so `/abs/tree/src/a.rs` and `./src/a.rs` name `src/a.rs`), and after it the end, or a character that is not ASCII alphanumeric, `_` or `-`, where a `.` followed by an ASCII alphanumeric does not end it (`src/a.rs:12` names `src/a.rs`; `src/a.rsx` and `src/a.rs.bak` do not; `src/store/x.py` names `src/store`). Lexical only; no file is read.
- `conflicting_unit(output, unit_id, queue, working_dir)`: the first writer entry in queue order other than `unit_id` with an `owns` path that the output names and that the failing unit does not own itself (`owned`). The output names a path when `names_path(output, path)` holds, or when it holds for the path without its leading `working_dir/`: a tool run in the working directory prints paths from there. A glob entry (`plan::schema::is_wild`) names no path and is skipped; `Some((id, owns.clone()))`. Two units of one stage may own one path when one waits for the other through `after` (the later unit is then the path's owner): a failure of the later unit that names that path is its own and no conflict. Add the tests `a_path_the_failing_unit_also_owns_is_no_conflict` and `a_path_printed_from_the_working_directory_is_a_conflict` (`working_dir` `app`, owns `app/src/b.ts`, output `src/b.ts:12`).

### reviews.rs

- `owned(owns, path)`: both sides from the repository root (the queue's `owns` are mapped by `fill::rooted`), without a leading `./` or trailing `/`; true when, for `o` with a trailing `/**` removed, `path == o` or `path` starts with `o` followed by `/`, or when `verify::contracts::harness_matches(path, owns)` holds (an `owns` entry may be a glob: `src/store/*.py`). Cover a file, a directory, `src/store/**` and `src/store/*.py`.
- A private `next_review_id(queue)`: the smallest n ≥ 1 for which `review-<n>` names no entry.
- A private `review_entry(id, scope)`: `kind: Review`, `lane: Lane::Opus` (the lane names the provider only: a review entry's model and effort come from the guard's reviewer pin, CU1, never from the lane table; say so in the doc comment), `agent_type: Some(REVIEWER_AGENT_TYPE)`, `model: None`, `effort: None`, `brief` and `plan_brief` empty (the tick writes the brief and sets both), empty `after`, `owns`, `check`, `scope`, attempt 1, `Waiting`, the rest None or empty.
- `scoped_review(queue, entry, due)`: None when `queue.unscoped_review_queued` (from then on the stage session runs its own re-reviews, DP6). Else the due files `owned(&entry.owns, f)` holds for, in `due`'s order; every due file when `entry.owns` is empty (a fix entry names no files). None when that is empty or longer than `MAX_REVIEW_SCOPE`: the report format refuses a longer scope, and the unscoped review covers the files.
- `unscoped_review(queue)`: a private `unscoped_id(queue)` gives `UNSCOPED_REVIEW_ID`, or, when an entry has that id (a plan may name a unit so), `review-final-<n>` for the smallest n ≥ 2 no entry has. None when `unscoped_review_queued`, when no writer entry exists, when `exhausted_writer(queue)`, when a writer entry's verdict is not `Passed`, or when a review entry is `Waiting`, `Admitted` or `Started`; else `review_entry(unscoped_id(queue), None)`. An entry is the unscoped review by its kind and its absent `scope`, never by its id. The caller sets `unscoped_review_queued`.
- `stray_paths(queue, changed)`: the changed paths no writer entry's `owns` covers by `owned`, sorted, without duplicates.

## Tests to write

`checks_tests.rs`:

- `a_map_check_is_judged_by_exit_code_and_output`: `Extended` with `exit_code: Some(1)` and `stdout_contains: ["ok"]`: exit 1 with `ok` passes; exit 0 fails; exit 1 without `ok` fails; `stdout_not_contains` matched fails; a timeout fails. Rejects a judge that reads the exit code only.
- `an_assertion_reads_its_own_stream`: streams `("", "ok")`, exit 0: `stdout_contains: ["ok"]` fails and `stderr_empty: true` fails; `stdout_not_contains: ["bad"]` with `bad` in the streams' stdout and an `output` that no longer holds it: fails; no streams: each of the three fails, and a string criterion with exit 0 passes. Rejects a judge that reads the mixed log or its end.
- `a_string_check_passes_on_exit_zero`.
- `a_failure_with_no_other_writer_running_is_attributable` and `a_failure_while_another_writer_ran_is_not`: overlapping, ending exactly at the job's start, starting at its end, still running (`e: None`).
- `a_runner_reported_failure_while_others_ran_is_not_attributable`: the recorded output of a test runner from `loom/src/testrun/fixtures/` whose adapter classifies it as failed tests, with another writer's span over the job: false. Rejects charging a unit because a runner said so.
- `rerun_command_narrows_a_recognised_runner_to_its_failed_tests`: the same fixture and a command naming that runner: Some, the command holds a failed test's name and `expected` is the count of the names; a build failure or unparsed output: None; output whose failed count is higher than the names it lists: None; more names than `FAILED_TEST_CAP`: None (rejects a cut list); an `Extended` criterion with `stdout_contains`: None; `./scripts/check.sh`: None.
- `a_rerun_that_ran_too_few_tests_is_unproven`: a rerun with `expected` 2: recorded output of two passed tests: `Passed`; of one passed test, of none, unparsed output and a timeout: `Unproven`; of a failed test: `Failed`. Rejects a pass of one test that stands for two.
- `a_command_no_adapter_recognises_reads_none`: `./scripts/check.sh` and `make check && make lint`.
- `the_run_verdict_follows_its_five_rules`: pending; refused plus passed (`Passed`); a first failure that ran alone (`Unconfirmed`); a first failure that was overlapped (`Unconfirmed`); a rerun whose failure was overlapped (`Unconfirmed`); a rerun whose failure ran alone (`OwnFailure`); a rerun that passes (`Passed`). Rejects a verdict that charges a first failure, and one that charges a rerun a writer overlapped.
- `submission_respects_the_room`: three open commands, room 2: `[0, 1]`; a command with a job id is skipped.
- `names_path_matches_whole_paths_only`: the cases listed under `names_path` above, one assertion each.
- `the_conflicting_unit_is_the_other_owner`: output naming `src/b.rs`, entries a (owns `src/a.rs`) and b (owns `src/b.rs`): `conflicting_unit(out, "a", q)` is b; naming only a's own file: None.

`reviews_tests.rs`:

- `a_passed_unit_gets_a_review_of_its_due_files`: owns `[src/store]`, due `[src/store/a.rs, src/web/b.rs]`: scope `[src/store/a.rs]`, agent `loom-code-reviewer`, no model, no effort, id `review-1`; a second gets `review-2`.
- `nothing_due_queues_no_review`.
- `a_fix_entry_is_reviewed_over_every_due_file`.
- `no_scoped_review_after_the_unscoped_one`: `unscoped_review_queued` true and due files: None. Rejects a daemon that queues reviews after the drain, beside the session's own.
- `more_than_a_hundred_due_files_queue_no_scoped_review`.
- `an_owned_glob_covers_its_files`: owns `["src/store/*.py"]` and `["web/src/**"]`.
- `the_unscoped_review_is_queued_once_when_every_writer_passed`: not while a writer is `Checking`, not while a review is `Started`, not while an exhausted writer stands, not after the flag is set.
- `the_unscoped_review_never_takes_a_units_id`: a passed writer named `review-final`: the review's id is `review-final-2` and its scope None.
- `a_changed_path_no_unit_owns_is_stray`: sorted, deduplicated, owned paths and paths beneath an owned directory left out.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::decide::checks
cargo test --manifest-path loom/Cargo.toml --lib units::decide::reviews
rustfmt --edition 2021 --check loom/src/units/decide/checks.rs loom/src/units/decide/reviews.rs loom/src/units/decide/checks_tests.rs loom/src/units/decide/reviews_tests.rs
wc -l loom/src/units/decide/checks.rs loom/src/units/decide/reviews.rs
```

The unscoped review tests call w1's `exhausted_writer`; run the reviews tests once w1's file has no stub (`rg -F 'replaced by stage dispatch' loom/src/units/decide/ready.rs` prints nothing).

## Traps

- No toolchain name in production code or doc comments: the adapter registry is the only place a runner is known. Test fixtures may name one.
- Do not call `testrun::registry::recognize` in `adapter_read`: it takes the first recognised invocation of a compound command, and DP4 needs exactly one invocation.
- `crate::units` imports no `crate::commands`.

## Report

Files changed with line counts; each command and its result; the runner fixture you used; lines added and deleted outside tests; sentences made false (expected: none).
