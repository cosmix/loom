# Gate Pass Reuse Delivery

> Kept-pass invalidation, background restore, HOME race, zero-test filters

## A State Invalidation Placed Beside Its Consumer Missed Early Exits

**What happened:** the removal of `kept.json` for a completion that keeps no pass sat inside the acceptance phase, so a job stopped earlier (tree or head mismatch, static gap) left stale passes for the next job. A second hole survived that fix: a job killed during acceptance, or one whose save failed, left the previous run's file, so a criterion that had just failed could be reported as kept.

**Why:** the invalidation was written next to the code that reads the state, and the paths that never reach that code were not listed.

**Prevention:** put an invalidation before every early exit of the run, and remove stored state as soon as it is loaded when the run will write a replacement. Test with a job stopped before the phase and one killed inside it.

**Fix:** `forget_unless_eligible` at the top of `child_complete.rs::verify`; `run_keeping` removes the file right after loading it.

## A Background Restore Copy Reverted a Finished Edit

**What happened:** a fix worker's background mutation script ended with a `cp` that restored the source file after the worker had made its next edit, silently undoing it. Only the changed-on-disk notice showed it.

**Why:** the restore ran asynchronously against a file still being edited.

**Prevention:** a mutation probe restores in the foreground, with `git checkout -- <file>` when the file had no uncommitted work, before the next edit starts. Never restore from a background command.

**Fix:** the edit was made again.

## Confined Tests That Read HOME Ran Beside Tests That Pin It

**What happened:** four confined merge-check tests in `orchestrator/core/inbox_drain/tests_merge_check.rs` resolve the stage cache from `HOME` and were not `#[serial]`; new serial tests pinning `HOME` made one fail at completion. A failed gate is handed back, so the resolve still reported applied and only `merged` was false. In a sandbox without user namespaces the tests skip, so local passes showed nothing.

**Why:** the attribute was on the sibling tests in `tests_merge.rs` and not copied; the `HOME` read is several calls down (`stage_cache/mod.rs::resolve_from_process`).

**Prevention:** a test that runs a confined command reads process environment and is `#[serial_test::serial]` (or `parallel`), with a comment saying why. When adding a test that changes `HOME` or `PATH`, search for confined tests without the attribute.

**Fix:** the four tests are serial.

## Test Filters Named a `#[path]` File and Selected Zero Tests

**What happened:** an acceptance criterion filtered `commands::verify_timing`, and briefs filtered `model_tests_plan_stats` and `wire_plan_stats`. Each selected zero tests: the files are mounted under other module names (`commands::verify::timing`, `model::tests::plan_stats`, `daemon::wire::plan_stats_tests`).

**Why:** the filter was derived from the file name.

**Prevention:** derive a Rust test filter from the declaring `mod` line, and run it once. A dry run reports a zero-test selection only as a note, so read every such note for a filter naming tests that already exist.

**Fix:** the criterion was disputed; workers used the module paths.
