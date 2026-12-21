# Tail And Shape Delivery

> Stage tail cost and unsafe rerun

## A Stage's Tail Cost More Than Its Work

**What happened:** a stage whose workers finished at minute 95 started its first gate at minute 167. It failed four criteria on frozen contract fixtures, two later full runs repeated the same four failures, the report named the contracts and printed none of their output although the cause was already recorded under mistakes, the contract dispute was refused twice with "changes contracts this filing does not dispute", and a stalled wait and then a verdict each started a fresh session.

**Why:** the agent decided when to run the gate, every run executed every check, a failed report carried no evidence, a dispute needed the agent to enumerate contracts and confirm the filing separately, and verdicts replaced the session.

**Prevention:** the daemon starts the gate; only failed checks rerun; a report prints the failing output and matching recorded causes; a replacement names its contracts; one wait covers filing and verdict; a waiting session is kept.

**Fix:** the [record of results](../architecture/kept-pass-reuse.md), the [failure excerpt](../architecture/verification-v2-gates.md#failure-excerpt-and-recorded-causes) and the [verdict flow](../architecture/adjudication-lifecycle.md#retirement-and-fresh-session-boundary).

## A Rerun by Name Recorded a Wrong Pass

**What happened:** the first version of the by-name rerun recorded failed names from whatever the adapter's pattern caught. A missed stdout assertion, a pytest id containing a space, a cargo target never started and a Go package dying with no `--- FAIL` line would each end as a held pass in a standard stage. Integration-verify completion hid it, since its confirming run executes everything.

**Why:** nothing checked that the names accounted for the whole failure.

**Prevention:** a shortcut that skips execution needs positive evidence that the skipped part passed: record names only when the exit code is the sole failed assertion and the run is shown to have reached its end. Probe it with runs that stop early.

**Fix:** `loom/src/testrun/accounting.rs` and `host_verify/child_rerun.rs`.

## A Brief Named a Constant Across a Layering Boundary

**What happened:** a brief told orchestrator code to import a constant from `crate::commands`; the worker stopped, because `loom/tests/layering_contracts.rs` forbids that import.

**Why:** the brief writer did not check the layering contract.

**Prevention:** a brief that names a cross-module item checks the layering contract first. A constant both sides need belongs in `models/constants.rs`.

**Fix:** `MAX_VERDICT_WAIT_SECS` lives in `models/constants.rs`.

## A Wait on `pgrep -f` Matched Its Own Shell

**What happened:** `while pgrep -f <pattern>` in the same shell command never ended: the pattern matched the waiting shell.

**Why:** `-f` matches full command lines, the loop's included.

**Prevention:** read the background task's output file, or wait on the process id; never poll by pattern.

**Fix:** none needed in the tree.

## The Stage Base Did Not Compile Its Lib Tests

**What happened:** one commit added a test that set a field an earlier merged change had removed, so every lib test, the next stage's contracts included, failed to compile.

**Why:** the two changes were verified apart and the merged tree's test build was never compiled.

**Prevention:** after merging the target into a change, compile the tests (`cargo test --no-run`, or the language's type-check over test files) before handing the branch to a dependent stage.

**Fix:** the stale field line was removed.
