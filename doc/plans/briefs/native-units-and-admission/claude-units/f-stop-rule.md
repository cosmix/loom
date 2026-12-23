# claude-units / f-stop-rule

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: agy neon, effort high; common.md rule 13 binds you. About 27 minutes: the queue's answer about 12, the Stop rule about 15. Starts when a-token-claim returns, beside c, d and e.

## Goal

The two places where the queue speaks to a session that has to act. Item CU5's decision: `units::watch::answer`, the pure function behind `loom subagents watch --queue` (worker e-watch-queue writes the wait that calls it). Item CU6: when the stage session stops while its unit queue holds admitted, unclaimed Claude units, the Stop hook blocks the stop with the spawn lines, at most three times per session, before any other rule of the hook decides.

## Files owned

- `loom/src/commands/hook/idle_stop_units.rs` (created by the skeleton with `MAX_UNIT_STOP_BLOCKS` and the stub `unit_stop_reason`, and declared in `commands/hook/mod.rs`; delete its `#![allow(dead_code)]` line when the body is written)
- `loom/src/commands/hook/idle_stop_units_tests.rs` (new; `#[cfg(test)] #[path = "idle_stop_units_tests.rs"] mod tests;` in `idle_stop_units.rs`)
- `loom/src/units/watch.rs` (created by the skeleton with `QueueAnswer` and the stub `answer`; you write the body)
- `loom/src/units/watch_tests.rs` (new; `#[cfg(test)] #[path = "watch_tests.rs"] mod tests;` in `watch.rs`)
- `loom/src/commands/hook/idle_stop.rs` (one call, `super::idle_stop_units::unit_stop_reason`; the module line is the skeleton's)

## Read first

- `loom/src/commands/hook/idle_stop.rs` at the stage base. At 3d7d3271f: `block_line` resolves `stop_role`, opens the session scratch directory (`safe_open_dirfd`, `flock_exclusive`), checks the heartbeat names this session and stage, then builds `StopFacts` and calls `block_reason`, which calls `decide` (the children-quiet gate) for `StopRole::StageWork`. Plan 1 (stage `dispute-fast-path`) adds a dispute rule in a module beside this file before this stage runs: find where it is called, and add the unit rule as one more branch of the same kind. The block marker `.idle-stop` with `MAX_IDLE_STOP_BLOCKS` stays untouched.
- `read_marker` and `write_marker` in the same file: `read_bounded_at(&scratch_fd, name, max)`, `is_not_found`, `publish_in_dir(&scratch_fd, name, bytes, 0o600, false)`.
- `units::queue::{load, UnitQueue, QueueEntry, UnitState, UnitKind, Verdict, StartRefusal, REFUSED_GRACE_SECS}` (shared-types.md), `units::token::admitted_lines`, `commands::hook::reviewer_model::resolve_for` (made `pub(crate)` by the skeleton), `utils::text::single_line`.

## The queue's answer (`units/watch.rs`)

`answer(queue, admitted, now) -> Option<QueueAnswer>`: what the queue asks of the session now, or `None` while it moves without the session. The declaration is in skeleton-surface.md section 4b.

An entry **moves** when one of these holds:

- its state is `Admitted`, or `Ended` with verdict `Checking` or `Unconfirmed`;
- its state is `Started` and its `refused` is absent or no older than `REFUSED_GRACE_SECS`. Stage `dispatch` sets `refused` on a started entry whose native worker ended while its processes are not proven stopped: the entry stays `Started` and only the session or the operator can free it;
- its state is `Waiting`, it is not `held`, its `refused` is absent or no older than `REFUSED_GRACE_SECS` (`now - refused.since`), and every id in its `after` names an entry whose verdict is `Passed` or that itself moves.

So an entry behind an exhausted, undecided, held or refused one does not move, however long the chain. Compute it to a fixed point in a private `fn moving(queue, now) -> HashSet<&str>`: start with the entries of the first two rules, then add `Waiting` entries whose condition holds until a pass adds none. An `after` id that names no entry, and a cycle, never move.

In this order:

1. `admitted` not empty: `Admitted(admitted)`. The lines come from `token::admitted_lines`, the function the guard's denial and the Stop rule print from.
2. Every writer entry has verdict `Passed`, every `Review` entry is `Ended`, and `queue.unscoped_review_queued`: `Drained`. The last condition keeps the watch from reporting a drain in the tick between the last writer passing and the daemon queuing the unscoped review (DP6).
3. No entry moves, and some entry needs the session: `Decide` with one line per such entry, in id order:
   - verdict `Exhausted`: `- <id>: exhausted after attempt <attempt> on lane <spelling>` (`entry.lane.as_str()`);
   - verdict `Undecided`: `- <id>: undecided: its check could not be judged (its confirmation runs were overlapped by other writers, or its check jobs ended without running the command); see <path>`, the path `units/<stage-id>/checks/<id>-<attempt>.json` relative to the work directory. The check run there holds what the session needs for either cause, the first failure or the job's reason among it; `answer` reads no file and does not tell the causes apart;
   - `held`: `- <id>: held by the stage-start check`;
   - `Waiting` with a `refused` older than the grace: `- <id>: cannot start: <text>`, the text through `single_line`;
   - `Started` with a `refused` older than the grace: `- <id>: cannot go on: <text>`, the text through `single_line`.
4. Otherwise `None`.

## The Stop rule

`idle_stop_units.rs`, declared by the skeleton in `commands/hook/mod.rs` as the private `mod idle_stop_units;` (skeleton-surface.md section 4a); `idle_stop.rs` reaches it as `super::idle_stop_units`:

```rust
//! Stop rule for a daemon-run stage: admitted Claude units wait for the session to spawn them (CU6).

/// How many times one session's stop is blocked for admitted units; counted apart from the idle-stop blocks.
pub(super) const MAX_UNIT_STOP_BLOCKS: u32 = 3;
const UNIT_MARKER_NAME: &str = ".idle-stop-units";
const MAX_UNIT_MARKER_BYTES: usize = 32;

/// The reason to block this stop, or None. Counts the block in the session's scratch directory.
pub(super) fn unit_stop_reason(work_dir: &Path, stage_id: &str, scratch: &OwnedFd) -> Option<String>;
```

`unit_stop_reason`:

1. `units::queue::load(work_dir, stage_id)` must be `Ok(Some(_))`; anything else is `None` (no queue: the stage is no daemon-run stage; an unreadable queue never blocks a stop).
2. `lines = token::admitted_lines(work_dir, stage_id, resolve_for(Some(work_dir), Some(stage_id)).ok().as_ref())`; an error or an empty list is `None`.
3. The count: the marker holds one decimal number and a newline. It never reads the heartbeat: moving the heartbeat between stops does not reset it. Absent is 0; unreadable or malformed counts as spent (`MAX_UNIT_STOP_BLOCKS`). At or above the cap: `None`.
4. Write `count + 1`; a failed write is `None` (an uncounted block could repeat without end).
5. `Some(format!("Stage {stage_id} runs a unit queue and {n} admitted unit{s} wait for this session to spawn {them}. Spawn each exactly as listed, all in one message, in the background, then run \`loom subagents watch --queue\`.\n{lines joined by \n}"))` with the singular for one unit.

The call goes in `idle_stop.rs` after plan 1's dispute branch and before the children-quiet gate. At 92a48901c `block_line` checks the heartbeat, then `if let Some(answer) = dispute::dispute_block(..) { return answer; }` (the rule in `idle_stop_dispute.rs`), then hands an `IdleStop` to `idle_block`, which resolves the role with `stop_role`, reads the marker facts and calls `block_reason`. Plan 1 requires its dispute rule to answer first: a session with a filed dispute and an admitted unit must get the dispute block, and nothing may return early before that branch. So put the unit rule in `idle_block`, right after `let role = stop_role(stage, work_dir, session_id)?;`:

```rust
    if matches!(role, StopRole::StageWork) {
        if let Some(reason) = super::idle_stop_units::unit_stop_reason(work_dir, &stage.id, stop.scratch_fd) {
            return Some(json!({"decision": "block", "reason": reason}).to_string());
        }
    }
```

If the dispute branch is absent at the stage base, stop and report: the order above is a seam with plan 1. Add nothing else to `idle_stop.rs` (383 lines at 92a48901c); it must stay under 400 lines (`wc -l`).

## Tests (`watch_tests.rs`)

Queues built in memory, `now` passed explicitly.

- `admitted_units_come_first`: an admitted line and an exhausted entry: `Admitted`.
- `a_moving_queue_has_no_answer`: one entry `Started`: `None`; one `Ended` with `Unconfirmed`: `None`.
- `every_writer_passed_and_reviews_done_is_drained`.
- `no_drain_before_the_unscoped_review_is_queued`: every writer passed, `unscoped_review_queued == false`: `None`. Rejects a drain the daemon has not finished.
- `an_open_review_holds_the_drain`: a review entry `Started`: `None`.
- `an_exhausted_unit_asks_for_a_decision`: `Decide(["- w2: exhausted after attempt 3 on lane opus"])`.
- `a_dependent_does_not_hide_the_decision`: w1 exhausted, w2 waiting `after: [w1]`, w3 waiting `after: [w2]`: `Decide` with w1's line alone. The same with w1 undecided and with w1 held. Rejects a rule that counts every waiting entry as moving, under which the session is never told.
- `an_undecided_unit_asks_for_a_decision_and_names_its_outputs`: an entry with verdict `Undecided`, attempt 1: `Decide` with one line that holds `w3: undecided` and `checks/w3-1.json`; it is not `Drained`.
- `a_unit_that_cannot_start_asks_for_a_decision`: a waiting entry with `refused` 61 s old and the text `brief not\nfound`: `Decide(["- w1: cannot start: brief not found"])`; 59 s old: `None`.
- `a_worker_whose_processes_are_not_proven_stopped_asks_for_a_decision`: a `Started` entry with `refused` 61 s old and the text `processes not\nproven stopped`, and w2 waiting `after: [w1]`: `Decide(["- w1: cannot go on: processes not proven stopped"])`; 59 s old: `None`. Rejects a rule that counts every started entry as moving.
- `a_held_unit_beside_a_moving_one_waits`; `a_dependent_of_a_moving_unit_moves`: w1 started, w2 after w1: `None`.
- `a_cycle_never_moves`: w1 after w2, w2 after w1, w3 exhausted: `Decide` with w3's line.

## Tests (`idle_stop_units_tests.rs`)

A temp work dir with a queue (`units::queue::update`) and tokens (`token::write`); a temp scratch directory opened with `safe_open_dirfd`.

- `admitted_units_block_the_stop_with_their_lines`: two admitted tokens: `Some` whose text holds both `token::spawn_line` lines and `loom subagents watch --queue`.
- `admitted_units_block_a_stop_three_times`: one admitted token; before each of four calls write the stage heartbeat again with a later timestamp (`orchestrator::monitor::heartbeat_path`, as `block_line` reads it): calls 1 to 3 give `Some`, call 4 gives `None`. Rejects a count that resets when the heartbeat moves: an earlier Stop rule re-armed on every heartbeat and had no bound (the knowledge records it among the stage-throughput mistakes). Also a contract of the stage.
- `the_block_ends_when_the_units_are_spawned`: after one block, claim the token with `token::claim`: the next call is `None` and the marker count is unchanged.
- `a_claimed_unit_does_not_block`: the only token claimed with `token::claim`: `None`.
- `a_stage_without_a_queue_never_blocks`.
- `a_malformed_marker_counts_as_spent`: marker `x\n`: `None`.
- `the_idle_marker_is_untouched`: after a unit block, `.idle-stop` does not exist.

Add `a_filed_dispute_answers_before_the_unit_rule` (a session with a filed dispute and one admitted unit gets the dispute block and the unit counter is not raised) under the same condition as the next test, and report it otherwise. Also add, in `idle_stop_units_tests.rs`, `a_unit_block_comes_before_the_children_quiet_gate` only if `block_line` can be driven from a test at the stage base without a live session; otherwise report that the call site is covered by review.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::watch
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop
cargo test --manifest-path loom/Cargo.toml --test idle_stop_writer_contracts
rustfmt --edition 2021 --check loom/src/units/watch.rs loom/src/units/watch_tests.rs loom/src/commands/hook/idle_stop_units.rs loom/src/commands/hook/idle_stop_units_tests.rs loom/src/commands/hook/idle_stop.rs
wc -l loom/src/commands/hook/idle_stop.rs
```

## What the session reads and what ends the block

The session reads the block reason: the sentence naming the stage and the number of admitted units, the instruction to spawn each exactly as listed in one message in the background and then run `loom subagents watch --queue`, and one `token::spawn_line` per admitted unit, the lines the guard's denial and the watch print. After the fourth stop the session is idle with units admitted and the gate held by them; the hung-session handling of the tree replaces it when its heartbeat is stale, and the replacing session is offered the same tokens (a token names a unit and an attempt, never a session). Read the threshold of that handling at the stage base (`rg -n -i 'hung|stale' loom/src/orchestrator/monitor`) and give the number in your report; change nothing there. The block ends in one of two ways: the session spawns the units (each spawn claims its token, `admitted_lines` turns empty and the rule returns `None`), or the session stops a fourth time, which goes through whatever the queue holds. The count lives in `.idle-stop-units` only; the heartbeat, the idle-stop marker and `stop_hook_active` never reset it. `loom-relay-stop.sh` lets a stop with `stop_hook_active` through, so a session that stops again at once after a block is not blocked a second time. A session that then stays silent is the hung-session recovery's case.

## Traps

- `answer` reads the values it is given and nothing else: no file, no clock. No `crate::commands` import in `units/watch.rs` (`loom/tests/layering_contracts.rs`).
- The rule runs before `decide`: it blocks even while subagents run, since admitted units wait for a spawn, not for the running ones.
- `loom-relay-stop.sh` already skips a stop with `stop_hook_active`; nothing changes in shell.
- Never touch the `.idle-stop` marker or `MAX_IDLE_STOP_BLOCKS`.

## Report

Files changed with line counts, where plan 1's dispute branch sits and where you put the unit branch, each check and its result, any statement here the tree contradicted, lines added and deleted outside tests.
