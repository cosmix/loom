# False Stall Reports of the Scheduler Loop

> False stall alarms

## The 60 s Stall Rule Reported Slow Scheduler Work as a Stalled Loop (2026-11-08)

**What happened:** `loom status` showed "orchestrator loop stalled" with the restart advice (`loom stop`, then `loom run`) while the scheduler was healthy and inside brief generation, resolved-merge verification or a provision entry. Following the advice would have killed the work in flight.

**Why:** `STALL_THRESHOLD_SECS` (60 s, `loom/src/orchestrator/tick.rs`) assumed slow scheduler-thread work never reached 60 s. Only provisioning re-stamped the tick (a private helper in `provision_gate.rs`); every other long operation left the tick stale and read as a hung loop.

**Prevention:** wrap any scheduler-thread operation that can exceed a few seconds in `busy::while_busy` (`loom/src/orchestrator/busy.rs`) with a ceiling in `BusyOp::ceiling_secs`, and keep the global ceiling above the longest per-operation one. Do not raise the 60 s constant. Shape and rules: [Daemon Liveness and Loop Health](../architecture/status-data-model.md#daemon-liveness-and-loop-health).

**Fix:** the tick gained a third `busy <op> <started_at> <stage_id>` line, `busy::loop_state` became the one classifier every status surface calls, and the provision-only ticker moved into `busy.rs`.

## The before_stage Checks Were Left Out of the Busy Wraps

**What happened:** with 9 of 12 stages merged, resetting a blocked stage made the daemon run its `before_stage` compile for over five minutes. `loom status` and the web UI reported "orchestrator loop stalled ... stuck in spawning" with the restart advice. A restart would have killed the check that unblocked the stage.

**Why:** the busy wraps covered provisioning, which the same pre-spawn gate runs next, but not the `before_stage` checks before it. The 30-minute global ceiling was also below the hour a plan may give one check, so a wrap alone would still have reported a long healthy check as a stall.

**Prevention:** when wrapping one step of a synchronous path, list every command the path runs. Derive an operation's ceiling and stall limit from the longest timeout its schema accepts. Before following the restart advice, look for a child command under the daemon process.

**Fix:** each check runs in its own `busy::while_busy` wrap (`stage_preflight.rs`), and `BusyOp::stall_secs` gives each operation its own stall limit.
