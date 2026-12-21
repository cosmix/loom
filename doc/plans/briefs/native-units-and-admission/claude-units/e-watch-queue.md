# claude-units / e-watch-queue

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: agy neon, effort high; common.md rule 13 binds you. About 28 minutes. Wave 2: starts when a-token-claim returns, beside c, d and f.

## Goal

Item CU5: `loom subagents watch --queue` takes no selector and tells the stage session when to act on its unit queue. The skeleton adds the flag and a `todo!` at the top of `wait::run`; you replace it.

## Files owned

- `loom/src/commands/subagents/wait/mod.rs`
- `loom/src/commands/subagents/wait/model.rs`
- `loom/src/commands/subagents/wait/output.rs`
- `loom/src/commands/subagents/wait/identity.rs` (one visibility change)
- `loom/src/units/watch.rs` (created by the skeleton with `QueueAnswer` and the stub `answer`: you write the body there, and `queue.rs` imports both from `crate::units::watch`)
- `loom/src/commands/subagents/wait/queue.rs` (new; declared `mod queue;` in `wait/mod.rs`; it holds `run_queue` only)
- `loom/src/commands/subagents/wait/queue_tests.rs` (new; `#[cfg(test)] #[path = "queue_tests.rs"] mod tests;` in `queue.rs`)

## Read first (at 3d7d3271f)

- `wait/mod.rs`: `WatchRequest`, `run` (identity, `LeaseDir::open`, `prune_results`, `acquire` with the timeout and `env!("LOOM_COMMIT")`, `existing_wait` for `AlreadyWaiting` and `Busy`, `own_wait`), `reject_legacy_form`.
- `wait/identity.rs`: `scope_from_environment() -> Result<IdentityScope>` (private) checks `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`, that the session owns the stage and that the current directory is in its worktree; `IdentityScope`; a native-only worker set uses `loom_session_id` as `parent_session_id`.
- `wait/lease.rs` and `lease_fs.rs`: the lease directory is keyed by repository, stage, loom session and parent session; `acquire` returns `AlreadyWaiting` for an equal worker set and `Busy` for another; `finish` writes the result with a `TerminalOutcome`; `validate_lease` refuses a lease whose `schema_version` differs from `WAIT_SCHEMA_VERSION`.
- `wait/engine.rs`: `POLL_INTERVAL` (2 s), `Sleeper`, `ThreadSleeper`, `deadline_state` use.
- `wait/model.rs`: `WAIT_SCHEMA_VERSION = 2`, `EXIT_*`, `EventOutcome`, `WaitEvent`, `exit_code`. `wait/output.rs`: `event`, `emit`, `human_line`, `outcome_label`.
- `units::queue::{load, UnitQueue, QueueEntry, UnitState, UnitKind, Verdict}`, `units::lane::spec`, `units::token::admitted_lines`, `commands::hook::reviewer_model::resolve_for`.

## The change

### Outcomes and exit codes (`model.rs`, `output.rs`)

- `EventOutcome` gains `Admitted`, `Drained`, `Decide` (serialized `admitted`, `drained`, `decide`). `pub const EXIT_DRAINED: i32 = 7;` and `pub const EXIT_DECIDE: i32 = 8;`. `exit_code`: `Admitted` 0, `Drained` `EXIT_DRAINED`, `Decide` `EXIT_DECIDE`.
- `TerminalOutcome` does not change, and `WAIT_SCHEMA_VERSION` stays 2: the lease file is the one parsed shape, and a queue wait records `TerminalOutcome::Succeeded` for each of the three answers, `TimedOut` at its deadline, `Interrupted` on a boot change. A version bump would turn every live lease of an older binary into an error (`validate_lease`).
- `WaitEvent` gains `#[serde(skip_serializing_if = "Vec::is_empty")] pub units: Vec<String>`; `output::event` sets it empty. `outcome_label`: `Admitted` "admitted (spawn each unit below exactly as listed, in one message, in the background, then run the watch again)", `Drained` "drained (every unit passed and the reviews are done: go on to the stage's tail)", `Decide` "decide (no unit can move until the stage session acts)". `emit` in human form prints the event line and then each entry of `units` on its own line.

### The queue answer (`loom/src/units/watch.rs`, where the skeleton declared it as `pub`; only `run_queue` is in `queue.rs`)

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum QueueAnswer {
    /// The admitted, unclaimed Claude units, one spawn line each.
    Admitted(Vec<String>),
    Drained,
    /// One line per entry exhausted, undecided or held.
    Decide(Vec<String>),
}

/// Pure: what the queue says now, or None while it still moves without the session.
pub(super) fn answer(queue: &UnitQueue, admitted: Vec<String>) -> Option<QueueAnswer>;

pub(super) fn run_queue(timeout_secs: u64, json: bool) -> Result<()>;
```

`answer`, in order. An entry **moves** when it is `Waiting` and not `held`, `Admitted`, `Started`, or `Ended` with verdict `Checking` or `Unconfirmed`.

1. `admitted` not empty: `Admitted(admitted)`. The lines come from `token::admitted_lines`, the same function the guard's denial and the Stop rule print.
2. No entry moves, no entry is held, no entry has verdict `Exhausted` or `Undecided`, every `Review` entry is `Ended`, and `queue.unscoped_review_queued`: `Drained`. The last condition keeps the watch from reporting a drain in the tick between the last writer passing and the daemon queuing the unscoped review (DP6).
3. No entry moves and some entry is held or has verdict `Exhausted` or `Undecided`: `Decide` with, per such entry in id order, `- <id>: exhausted after attempt <attempt> on lane <spelling>` (`lane::spec(entry.lane).spelling`), `- <id>: undecided: its check failed while other units wrote and three confirmation runs were overlapped; both outputs are in <path>` (the path is `units/<stage-id>/checks/<id>-<attempt>.json` under the work directory, written relative to it; the check run there holds the first failure and the last one) or `- <id>: held by the stage-start check`.
4. Otherwise `None`.

`run_queue`:

- `identity::scope_from_environment()` (make it `pub(super)`); an error prints `output::emit_unknown` and exits `EXIT_UNKNOWN`, as `run` does.
- The identity: the scope's repository, worktree, stage and loom session; `parent_session_id` is the loom session id; `workers` empty. So one queue watch runs per stage session: a second returns `AlreadyWaiting` (exit 4), and a native-only `--worker` watch of the same session is `Busy` while it runs. The one-lease rule stays as it is.
- Lease handling as `run` does (`LeaseDir::open`, `prune_results`, `acquire`, `existing_wait` for the two conflict outcomes).
- Owner: emit the `Waiting` event; loop: read (`queue::load`; `Ok(None)` is an unknown answer "this stage has no unit queue"; `Err` is unknown with the error; `admitted_lines(work_dir, stage, resolve_for(Some(work_dir), Some(stage)).ok().as_ref())`, an error unknown), `answer`; a `Some` ends the wait; else `deadline_state`: `Remaining` sleeps `POLL_INTERVAL.min(remaining)`, `Expired` ends `TimedOut`, `BootChanged` or an error ends `Interrupted`. An unknown answer ends the wait at once with `EventOutcome::Unknown` (exit 5) and the detail.
- `finish` with the `TerminalOutcome` above; emit the terminal event with `units` set; exit with `exit_code` when it is not 0.
- Put the loop in `fn wait_for_queue(read: &dyn Fn() -> Result<Option<QueueAnswer>, String>, deadline: &BootDeadline, clock: &dyn BootClock, sleeper: &dyn Sleeper) -> (EventOutcome, Vec<String>, Option<String>)` so tests drive it with the fake clock and sleeper the engine tests use.

`wait::run`: the skeleton's `if request.queue { todo!(..) }` becomes `if request.queue { return queue::run_queue(request.timeout_secs, request.json); }`. `reject_legacy_form` and its message stay unchanged (tests pin it).

## Tests (`queue_tests.rs`)

Queues built in memory; `wait_for_queue` driven with the fake `BootClock` and a counting `Sleeper` from `engine_tests.rs` or `lease_tests.rs` (name the helper you reused).

- `admitted_units_come_first`: an admitted line and an exhausted entry: `Admitted`.
- `a_moving_queue_has_no_answer`: one entry `Started`: `None`; one `Ended` with `Unconfirmed`: `None`.
- `every_writer_passed_and_reviews_done_is_drained`.
- `no_drain_before_the_unscoped_review_is_queued`: every writer passed, `unscoped_review_queued == false`: `None`. Rejects a drain the daemon has not finished.
- `an_open_review_holds_the_drain`: a review entry `Started`: `None`.
- `an_exhausted_unit_asks_for_a_decision`: `Decide(["- w2: exhausted after attempt 3 on lane opus"])`.
- `an_undecided_unit_asks_for_a_decision_and_names_its_outputs`: an entry with verdict `Undecided`, attempt 1: `Decide` with one line that holds `w3: undecided` and `checks/w3-1.json`; it is not `Drained`.
- `a_held_unit_with_nothing_moving_asks_for_a_decision`; `a_held_unit_beside_a_moving_one_waits`.
- `the_wait_returns_the_first_answer`: `read` gives `None`, `None`, `Admitted`: two sleeps of `POLL_INTERVAL`, outcome `Admitted`.
- `the_wait_times_out`: `read` always `None`, the clock past the deadline: `TimedOut`.
- `an_unreadable_queue_is_unknown`: `read` gives `Err`: `Unknown` with the detail, no sleep.
- `exit_codes_of_the_queue_answers`: 0, 7, 8.
- `a_queue_event_serializes_its_units` and `an_event_without_units_has_no_units_key` (the JSON stream of a worker wait is unchanged).

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait
cargo test --manifest-path loom/Cargo.toml --test subagent_owned_wait
rustfmt --edition 2021 --check loom/src/commands/subagents/wait/queue.rs loom/src/commands/subagents/wait/queue_tests.rs loom/src/commands/subagents/wait/mod.rs loom/src/commands/subagents/wait/model.rs loom/src/commands/subagents/wait/output.rs loom/src/commands/subagents/wait/identity.rs
wc -l loom/src/commands/subagents/wait/*.rs
```

## Traps

- The poll guard (`hooks/guard/discipline/progress/subagents.rs::flags`, read at 3d7d3271f) keys a watch by its `--worker` values and returns no key for an unknown flag, so `loom subagents watch --queue` is never counted as a repeated watch. That file is outside this stage: do not change it, and report if the stage base changed it.
- Do not change `TerminalOutcome` or `WAIT_SCHEMA_VERSION`.
- No `units` import reaches `commands`; `commands` may import `units`.
- `wait/mod.rs` is 266 lines at 3d7d3271f: put the queue code in `queue.rs`, not there.

## Report

Files changed with line counts, the test helpers you reused, each check and its result, any statement here the tree contradicted, lines added and deleted outside tests.
