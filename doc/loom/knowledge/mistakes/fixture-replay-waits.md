# Fixture Replay Waits

> Test waits on state already held or on any answer race async writes

## A Fixture-Replay Test Waited on the State It Already Held

**What happened:** `plan_session::bridge::tests_slash::p2_usage_context` failed once in a full suite (15066 passed, 1 failed) and reproduced 2 of 12 runs with CPU burners at `--test-threads=64`: the paste queued (`Queued q-2`) instead of being delivered.

**Why:** `fixture_replay.rs::Replay::until` only appends fixture lines to the spool, and `session(&h)` starts `Idle`, so `wait_state(Idle)` passed on the pre-replay state before the bridge read the replayed `UserPromptSubmit`. A wait on a state the session already holds proves nothing about a write that has not been consumed yet.

**Prevention:** after `until()`, call `Replay::consumed(h, s)` before any state wait the session may already satisfy; it waits until `session.flow.applied` (`driver.rs`, never pruned) holds a key for each written spool line's `received_at`. It covers spool lines only: transcripts have no mark, so a test asserting transcript-derived state right after `consumed()` can still race. The match is by count per `received_at`, sound because the bridge's key hashes the payload, which holds `session_id`; two fixture lines in one millisecond that differ only outside the payload over-count and the wait times out after 5 s, loudly. Prefer `wait_until` on the effect itself when the effect is observable. Open helper items: [fixture-replay leftovers](../concerns/code-quality-and-hook-debt.md#fixture-replay-test-helper-leftovers).

## Polling for any answer, then asserting a newer version

**What happened:** `test_compare_from_before_merge_resolves_the_capture_time` waited for the compare route to return 200 and asserted the second merge base; on slower macOS runners the first BeforeMerge version already satisfied the route, so it saw the first base.
**Why:** versions are made asynchronously after the emit; any 200 did not mean the second version existed.
**Prevention:** when an async stage produces ordered versions, wait for the exact expected content.
**Fix:** the loop waits until `before` is the second merge base.

## Bridge Tests Kept the Deleted Solo Path's Queue Semantics

**What happened:** two `plan_session/bridge/tests_slash_more.rs` tests sent a message after a local command timed out and expected the queue to stay paused. Since the solo single-chat path was deleted, `enqueue` clears the pause unconditionally (the room worker's hand-off after a timed-out head). The tests passed only when their transcript records reached the bridge in the same 20 ms tick as the send, and failed on a loaded macOS runner.
**Why:** dropping the `step.rooms` condition changed what a send does after a timeout, and no test exercised the gap between the send and the next tick.
**Prevention:** a test that needs a paused queue queues its message before the timeout. When a mode branch is deleted, check the tests that relied on the dropped branch.
**Fix:** `time_out_with_one_queued` and `assert_pasted_a_settle_after` in `tests_slash_more.rs`.
