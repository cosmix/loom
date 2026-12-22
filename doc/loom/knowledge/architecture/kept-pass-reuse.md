# Kept Pass Reuse

> Gate results record and self-starting gate

## The Record of Results

A stage attempt records each acceptance criterion's latest result, pass or fail, in `<state root>/verification/<stage>/results.json` (`host_verify/results.rs`): the tree it ran on (HEAD and tree digest), the criterion's contract digest, its execution identity, the job id and, for a failure, how to rerun it (`Rerun::Whole` or `Rerun::Tests`). The record also holds the merge base and the last job that executed every criterion of a full selection (`FullRun`). It is read and written under the stage lock, capped at 1 MiB (removed when a write would exceed it), and written only by the job that is still the stage's current running job (`record`). It is bound to the attempt: a new session, a handoff and a daemon restart keep it.

Acceptance criteria are held, and a continued check job also holds a passed contract test under the key
`contract:<id>` (`host_verify/child_contracts_hold.rs`). A contract that fails ends its own recorded pass
before the next contract runs, and outdates the full checks remembered from before it
(`submit_recorded_outdated.rs`). Goal-backward checks, impact-selected tests, `after_stage`, static scans, test integrity and the review gate run on every full check and completion. A criterion with no contract digest (a command the pass cache refuses), or one reading memory journals, executes every time and its stored entry is removed.

## Run Classes and What Executes

`results::classify`, then `child_results.rs::plan_job`:

| Class | When | Executes |
| --- | --- | --- |
| `First` | no record; also every knowledge-stage job | every criterion |
| `Continued` | a record exists | what failed or has no result; a recorded pass with the same contract and execution digests is held |
| `Confirming` | integration-verify `complete` or verdict completion, unless every holdable criterion is held from a run on this exact tree and the last full run passed on it | every criterion, pass cache refreshed |
| `Forced` | `loom check --rerun`, `--no-cache`, or any cache policy other than `Use` | every criterion |
| `Answered` | a recorded result returned without running (set by statistics, never by the record) | nothing |

A held contract test follows the same classes: only a `Continued` check holds it. Forced, first, confirming,
`--contracts`, trial and completion runs execute every contract, and nothing may hold one while a frozen file
has drifted.

A held result is a passed outcome with `RunOrigin::Kept` and summary `✓ held: passed on <head> in job <id>: <command>`. A standard stage has no confirming run.

**What drops a result.** A changed contract or execution digest makes that criterion run. A record with another merge base is replaced. `results::forget` removes the record at `loom stage reset`, `loom stage retry` and when the daemon creates a new worktree for the stage. An unreadable merge base disables the record for that job.

## Failed Tests by Name

A failure records test names only when the exit code is the sole failed assertion, the command is one plain runner invocation (`testrun::rerun::sole_runner_invocation`), the run classified as failed, and the names account for every failure with evidence the run reached its end (`testrun/accounting.rs`, `names_every_failure`; `host_verify/child_rerun.rs`). Anything else records the whole command. A continued run narrows the criterion's own argv (`failed_only_argv`, which every registered adapter
implements) with the pass cache off. Eight parsers rest on documented formats alone and are marked unproven
(`testrun::UNPROVEN_FAILED_PARSERS`): a rerun resting on one is labelled in the report and counted
([test runner adapters](test-runner-adapters.md)). The narrowed pass counts only when it executed at least the named tests; a run that selects nothing, fails to build or cannot be read falls back to the whole command in the same job. A narrowed pass of an extended criterion skips `stdout_contains`, which the whole run already held.

## Asking: The Self-Starting Gate and the Recorded Answer

The daemon (`orchestrator/core/gate_autorun.rs`) submits a full `check` when a standard stage's writing workers have been quiet for `QUIET_PERIOD_SECS` (90 s) and the tree differs from the last ended full check, and one quiet period after an integration-verify session starts. A writer is any agent type outside `READ_ONLY_AGENT_TYPES` (`host_verify/submit_quiet_writers.rs`) or a native unit. It never supersedes a live job, cancels only its own, and cancels it when the quiet key moves. A daemon-started check that no session joined is not charged to `MAX_FAILED_RUNS`.

`loom check` and `loom stage complete` first compare HEAD, the tree digest, the selection and a digest of the gate's inputs outside the tree (`host_verify/submit_recorded_inputs.rs`: check definition, config, plan source, freeze record, accepted integrity and impact events, target tip, memory journal) with the last ended job (`submit_recorded.rs`). On a match they return that report marked as recorded and run nothing; the answered job carries a `recorded-from` file. `loom check --rerun` forces every check.

The only timing refusal left is a writing worker still out ([gate timing](verification-v2-gates.md#check-timing-refusals-in-stage-sessions)).

## Gate Counters

The child writes `run-facts.json` (class; per criterion `held_pass`, `by_name`). Each `history.jsonl` line carries the run class and queue wait, and `GateStats` (`plan_stats/record.rs`) counts `runs_first|continued|confirming|forced|answered`, `wait_secs`, `criteria_held`, `criteria_answered`, `held_pass_secs`, `reruns_by_name`, `tests_by_name` and `reruns_whole`. Records of schema versions 1 and 2 stay readable; `GateStats::has_run_classes` tells a record written without run classes from a recorded zero.

Open limits: [stage-throughput-followups](../concerns/stage-throughput-followups.md).

## Jobs of a Discarded Attempt

`results::forget` also drops the remembered runs and the daemon's markers, and writes the last submission order as a floor (`host_verify/submit_forget.rs`). A job at or below the floor is ignored when it ends, so a late run cannot seed the next attempt. The floor is by submission order because some legitimately remembered runs name no session.
