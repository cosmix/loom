Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w7-session-hold

Lane: opus (agent loom-senior-software-engineer), about 20 minutes. Wave 1: starts in one message with w1-decide-lifecycle, w2-decide-checks, w3-attempt-files and w10-check-streams. It needs no other worker's code.

Statements about the tree were read at 39d8f92d8. Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

A stage session that waits on its unit queue is silent: it runs `loom subagents watch --queue` in the background, which writes no heartbeat, and its turn has ended. The monitor takes a stage session for dead after three response budgets of silence (3 x 300 seconds by default), takes its agents down, cancels the stage's test jobs with them, and starts a new session; after two such recoveries it parks the stage for a human. A Claude subagent that runs, an active native worker, a foreground command and the stage's gate job each hold that line today. A unit's check is a test job, which holds nothing, and a unit that waits for room behind a working limit or a ceiling has no process at all. So a stage whose last units are in their checks for fifteen minutes would lose its session, its checks would start over, and the third time it would be parked. While the queue moves by itself, the session is waiting and not hung.

## Files you own

- `loom/src/orchestrator/monitor/hung_latch.rs` (367 lines: one module line, one re-export and one condition; nothing else), `loom/src/orchestrator/monitor/hung_latch_hold_tests.rs`
- `loom/src/orchestrator/monitor/hung_latch/queue_hold.rs` (new), `loom/src/orchestrator/monitor/hung_latch/queue_hold_tests.rs` (new)
- `loom/src/orchestrator/core/event_handler/recover_hung_forward.rs`, `loom/src/orchestrator/core/event_handler/recover_hung_forward_tests.rs`

## Read first (read-only)

- `hung_latch.rs`: `silence_completion_line` (the four holds and `HELD_LINE`), `host_job_holds_session` (reads the gate slot, `store::load_current`, and never a test job), and the child module `hung_latch/writer.rs` as the pattern for a child file.
- `recover_hung_forward.rs::foreground_stall_facts`: the same holds, asked a second time right before the takedown. `recover_hung.rs`: the order of the two.
- `loom/src/orchestrator/monitor/stall_line.rs` (`STALL_ESCALATION_MULTIPLIER`), `loom/src/orchestrator/core/event_handler/takedown_jobs.rs` (the takedown cancels test jobs).
- `loom/src/units/queue.rs` (skeleton, real): `load`, `UnitQueue`, `QueueEntry`, `UnitState`, `Verdict`, `REFUSED_GRACE_SECS`. `loom/src/units/token.rs` (skeleton, real): `admitted(work_dir, stage_id)`.
- Item CU6 of `common.md`: a session that stops with Claude units admitted and not spawned is replaced by this very mechanism. Your hold must not stop that.

## The change

### hung_latch/queue_hold.rs

```rust
//! The hold a stage's unit queue puts on its session's escalation.

/// Whether the stage's queue moves without its session: the session waits, and
/// its silence says nothing. False when the stage has no queue, when the queue or
/// its tokens cannot be read, when a Claude unit is admitted and not yet claimed
/// (only the session can spawn it, so a silent session is then replaced, CU6), and
/// when nothing in the queue moves by itself.
pub(crate) fn queue_holds_session(work_dir: &Path, stage_id: &str, now: DateTime<Utc>) -> bool;
```

1. `units::queue::load(work_dir, stage_id)`: anything but `Ok(Some(queue))` is false.
2. `units::token::admitted(work_dir, stage_id)`: a non-empty list, or an error, is false.
3. True when some entry moves by itself:
   - `Ended` with verdict `Checking` or `Unconfirmed`: its test job runs, waits for a slot or waits for a quiet tick;
   - `Waiting` with `ready_since` set, not `held`, and `refused` None or younger than `REFUSED_GRACE_SECS`: it waits for room or for the retry hold, and the daemon starts it.
   Entries in `Started` need no rule here: a running Claude subagent and an active native worker hold already. An entry that waits on `after` alone moves only when another entry does.

The file ends with `#[cfg(test)] #[path = "queue_hold_tests.rs"] mod tests;`. A pure private function over `(&UnitQueue, now)` decides step 3, so that its cases are tested without files.

The hold has no end of its own while the queue moves. It cannot last for good: a check's job has a timeout and a lost job is counted (DP4), a working limit grows back by time (AD1), and a ceiling frees with the units that hold it.

### The two callers

- `hung_latch.rs`: `mod queue_hold;` beside `mod writer;`, `pub(crate) use queue_hold::queue_holds_session;`, and in `silence_completion_line` one more operand of the condition that gives `HELD_LINE`: `|| queue_holds_session(work_dir, stage_id, heartbeat_watcher.now())`. Ask it last: it reads two files, and the others are cheaper.
- `recover_hung_forward.rs::foreground_stall_facts`: the same call, as one more operand of `held`, with `now` and `&self.config.work_dir`. Both are needed: the monitor's report and the takedown are two steps, and the second asks again.

The contract writer's own line (`hung_latch/writer.rs`) is not changed: a contract writer does not wait on the queue.

## Tests to write

`queue_hold_tests.rs`, with queues written by `units::queue::update` and tokens by `units::token::write` in a temporary work directory:

- `a_running_check_holds_the_session`: one entry `Ended` with `Checking`; the same with `Unconfirmed`. Rejects a hold that knows native workers and subagents only.
- `a_unit_waiting_for_room_holds_the_session`: `Waiting` with `ready_since`; without `ready_since`: false.
- `an_admitted_unclaimed_unit_does_not_hold_it`: a check running beside one admitted token: false. Rejects a hold that keeps a session which stopped spawning (CU6).
- `a_queue_that_needs_its_session_does_not_hold_it`: entries exhausted, undecided, held, and one whose `refused.since` is older than the grace, each alone: false. A drained queue: false.
- `a_stage_without_a_queue_and_an_unreadable_queue_hold_nothing`.

`hung_latch_hold_tests.rs` (add): `a_moving_queue_keeps_the_line_out_of_reach`: a stage session silent for 900 seconds with a budget of 300 and an entry in `Checking`: no escalating report; with the entry passed: the report is due.

`recover_hung_forward_tests.rs` (add): `a_moving_queue_holds_the_kill` with the file's `kill_held` helper, and `an_admitted_unspawned_unit_does_not`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::hung_latch
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::recover_hung
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/monitor/hung_latch.rs loom/src/orchestrator/monitor/hung_latch/queue_hold.rs loom/src/orchestrator/monitor/hung_latch/queue_hold_tests.rs loom/src/orchestrator/monitor/hung_latch_hold_tests.rs loom/src/orchestrator/core/event_handler/recover_hung_forward.rs loom/src/orchestrator/core/event_handler/recover_hung_forward_tests.rs
wc -l loom/src/orchestrator/monitor/hung_latch.rs loom/src/orchestrator/monitor/hung_latch/queue_hold.rs
```

## Traps

- Read the queue and the tokens only through `units::queue::load` and `units::token::admitted`; every other function of `units` that you might reach for is a stub in this worktree.
- The hold is read on every poll of a silent session: no git, no process, no lock.
- `HELD_LINE` keeps the first warning and holds back the escalation alone. Keep that.

## Report

Files changed with line counts; the commands and their results; any hold you found that already covers one of the two cases; lines added and deleted outside tests.
