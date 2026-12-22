# Verification Core Delivery

> Slots, holds, test jobs

## Shared TMPDIR Log Names Were Read as Own Evidence

**What happened:** stages logged to generic names under `$TMPDIR` and read another stage's output; a scratch crate copy went into the directory holding every session's scratchpad.

**Why:** `$TMPDIR` is shared by every stage session on a host.

**Prevention:** logs and scratch copies go under `$LOOM_SCRATCH_DIR` with a name that carries the stage. Build a scratch package there with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` and delete its target: it is a small tmpfs.

**Fix:** none in code; four memory entries from three stages, see [the proposed check](../concerns/verification-v2-followups.md#proposed-checks-from-verification-core).

## A Recorded Pass Was Dropped After Fallible Steps

**What happened:** a contract failure did not remove the earlier recorded pass when the tree changed or the job ended during a later check.

**Why:** the removal ran after later steps that could return early.

**Prevention:** remove a contradicted result where the failure is seen, before reporting and before any `?` or deadline.

**Fix:** `drop_failed` inside `run_full` and in the completion sink.

## Two Stages Merged Without a Combined Compile

**What happened:** one stage removed `RunnerConfig.slots` and another added a test that set it; the next stage's base did not build its tests.

**Why:** each branch compiled alone.

**Prevention:** compile test targets after each merge of parallel stages.

**Fix:** the field was removed from the test.

## Filtered Acceptance Missed the Consumers of a Changed Gate

**What happened:** tests of the review gate's callers, of hook counts, of binary-spawn listings and of the web bundle failed only at completion or on the merged tree.

**Why:** acceptance and unit runs followed the edited modules.

**Prevention:** a stage that changes a gate's rule runs the tests of every caller and fixture writer; one that deletes a hook, adds a test target that spawns the binary, edits `web/src` or adds a config key lists those targets (`config_api` and `user_config` for a key) in its acceptance.

**Fix:** the tests and the committed bundle were updated in integration-verify.

## Renaming a Function a Plan Pins

**What happened:** a fix replaced a function that another stage's `reachable` entry and a later plan's interface table named; no plain `loom check` runs the aggregated step, so it showed only at completion.

**Why:** the name was not searched in `doc/plans`.

**Prevention:** before renaming or removing a function, `rg` its name in `doc/plans`.

**Fix:** the original name was restored.

## A Daemon Tick Read an Agent-Writable File Unbounded

**What happened:** test-job admission read `package.json` with `fs::read_to_string`; a planted FIFO or `/dev/zero` link would block or exhaust the daemon.

**Why:** a reader written for trusted plan lint was reused on a path an agent writes.

**Prevention:** every daemon read of a worktree file is no-follow, bounded and non-blocking, and any expansion has a total budget.

**Fix:** `safe_read::read_to_string_no_follow` with a bound (`testrun/recognize.rs`).

## Smaller Traps

- `git ls-tree` applies pathspec magic, so a file named `:x` reads as deleted; pass `git --literal-pathspecs` when the path is data.
- An ancestor walk bounded by inequality walked past the tree when `.loom/work` resolved to it and bound `/` writable; bound it by containment as well.
- A worktree fixture with an absolute `.loom/work` link hid a hole that loom's relative link opens; build fixtures with the link loom creates.
- A test that asserts a dropped flock is free can read it held, because a spawned process shares the descriptor until exec; a guard another process observes unlocks in `Drop`.
- A Testing Library `findBy` resolves before a passive effect subscribes; wait for the effect of a later store write instead of asserting it at once.
- A vitest contract is selected by `<describe> > <it>`; run `-t '^<name>$'` and see it execute before a freeze.
- A native unit that shows no progress may be waiting on the shared cargo lock with its files complete; check the files before cancelling.
- Stop the fix worker and confirm the tree is still before a re-review is spawned.
