# claude-units / f-stop-rule

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: agy neon, effort high; common.md rule 13 binds you. About 15 minutes. Wave 2: starts when a-token-claim returns, beside c, d and e.

## Goal

Item CU6: when the stage session stops while its unit queue holds admitted, unclaimed Claude units, the Stop hook blocks the stop with the spawn lines, at most three times per session, before any other rule of the hook decides.

## Files owned

- `loom/src/commands/hook/idle_stop_units.rs` (created by the skeleton with `MAX_UNIT_STOP_BLOCKS` and the stub `unit_stop_reason`, and declared in `commands/hook/mod.rs`; delete its `#![allow(dead_code)]` line when the body is written)
- `loom/src/commands/hook/idle_stop_units_tests.rs` (new; `#[cfg(test)] #[path = "idle_stop_units_tests.rs"] mod tests;` in `idle_stop_units.rs`)
- `loom/src/commands/hook/idle_stop.rs` (one call, `super::idle_stop_units::unit_stop_reason`; the module line is the skeleton's)

## Read first

- `loom/src/commands/hook/idle_stop.rs` at the stage base. At 3d7d3271f: `block_line` resolves `stop_role`, opens the session scratch directory (`safe_open_dirfd`, `flock_exclusive`), checks the heartbeat names this session and stage, then builds `StopFacts` and calls `block_reason`, which calls `decide` (the children-quiet gate) for `StopRole::StageWork`. Plan 1 (stage `dispute-fast-path`) adds a dispute rule in a module beside this file before this stage runs: find where it is called, and add the unit rule as one more branch of the same kind. The block marker `.idle-stop` with `MAX_IDLE_STOP_BLOCKS` stays untouched.
- `read_marker` and `write_marker` in the same file: `read_bounded_at(&scratch_fd, name, max)`, `is_not_found`, `publish_in_dir(&scratch_fd, name, bytes, 0o600, false)`.
- `units::queue::load`, `units::token::admitted_lines`, `commands::hook::reviewer_model::resolve_for` (made `pub(crate)` by the skeleton).

## The change

`idle_stop_units.rs`, declared in `idle_stop.rs` beside `mod writer;` as `#[path = "idle_stop_units.rs"] mod unit_rule;`:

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

The call in `idle_stop.rs::block_line` comes right after plan 1's dispute branch (`if let Some(answer) = dispute::dispute_block(..) { return answer; }`) and before the children-quiet gate. Plan 1 requires its dispute rule to answer first: a session with a filed dispute and an admitted unit must get the dispute block, and nothing may return early before that branch. So the order is heartbeat check, marker facts, dispute branch, unit rule, children-quiet gate:

```rust
    if matches!(role, StopRole::StageWork) {
        if let Some(reason) = unit_rule::unit_stop_reason(work_dir, stage_id, &scratch_fd) {
            return Some(json!({"decision": "block", "reason": reason}).to_string());
        }
    }
```

If the dispute branch is absent at the stage base, stop and report: the order above is a seam with plan 1. Add nothing else to `idle_stop.rs`; it must stay under 400 lines (`wc -l`).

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
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop
cargo test --manifest-path loom/Cargo.toml --test idle_stop_writer_contracts
rustfmt --edition 2021 --check loom/src/commands/hook/idle_stop_units.rs loom/src/commands/hook/idle_stop_units_tests.rs loom/src/commands/hook/idle_stop.rs
wc -l loom/src/commands/hook/idle_stop.rs
```

## What the session reads and what ends the block

The session reads the block reason: the sentence naming the stage and the number of admitted units, the instruction to spawn each exactly as listed in one message in the background and then run `loom subagents watch --queue`, and one `token::spawn_line` per admitted unit, the lines the guard's denial and the watch print. After the fourth stop the session is idle with units admitted and the gate held by them; the hung-session handling of the tree replaces it when its heartbeat is stale, and the replacing session is offered the same tokens (a token names a unit and an attempt, never a session). Read the threshold of that handling at the stage base (`rg -n -i 'hung|stale' loom/src/orchestrator/monitor`) and give the number in your report; change nothing there. The block ends in one of two ways: the session spawns the units (each spawn claims its token, `admitted_lines` turns empty and the rule returns `None`), or the session stops a fourth time, which goes through whatever the queue holds. The count lives in `.idle-stop-units` only; the heartbeat, the idle-stop marker and `stop_hook_active` never reset it. A session that then stays silent is the hung-session recovery's case.

## Traps

- The rule runs before `decide`: it blocks even while subagents run, since admitted units wait for a spawn, not for the running ones.
- `loom-relay-stop.sh` already skips a stop with `stop_hook_active`; nothing changes in shell.
- Never touch the `.idle-stop` marker or `MAX_IDLE_STOP_BLOCKS`.

## Report

Files changed with line counts, where plan 1's dispute branch sits and where you put the unit branch, each check and its result, any statement here the tree contradicted, lines added and deleted outside tests.
