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

## Every Criterion Ran Twice and the Pass Cache Served Nothing

**What happened:** in the one finished plan that recorded gate figures, three standard stages each ran every criterion twice (40, 46 and 30 criteria runs, 481 s, 654 s and 518 s of gate wall time) and the pass cache served none of them. A retried completion kept passes only from its own earlier completion; a `loom check` job recorded nothing.

**Why:** the pass cache key is the criterion plus a content manifest of the whole tree, so any edit between the check and the completion voids every pass, and all three stages had a failed gate run plus a fix. The kept-pass ledger was bound to completions only and re-ran every kept criterion before a job could pass.

**Prevention:** moving the pre-completion check later, or dropping it, would not have helped: it is the first run of the workers' combined edits and runs beside the review, and the completion runs on the tree the fix round produced either way. The cost sits in what a completion re-runs after a change, so the remedy is to let a check record its passes with the change set they ran on and let the completion accept a test-runner pass when the impact-selected tests vouch for each changed file ([kept-pass-reuse](../architecture/kept-pass-reuse.md)). Judge the effect from `StageStats.gates` (kept criteria, gate wall time), not from the change in a single stage.

**Fix:** kept passes with check recording, the completion phases and the vouched set; `--no-cache` stays the way to force a full completion.

## A Test-File Heuristic Reused for Source Files Matched Body-Level Macros

**What happened:** a fix worker treated Rust source files whose macros may emit tests as `InlineOrUnknown` by reusing `MACRO_STATEMENT`, which matches any macro statement inside a function body (`tracing::warn!`, `bail!`). Nearly every source file would then never have been vouched.

**Why:** the brief said "item-level macro" and did not name the pattern to avoid or the scope (column 0) a source-file rule may match.

**Prevention:** when a brief reuses a test-file heuristic for source files, state which scope the pattern must match and require a positive test that a body-level macro stays vouchable.

**Fix:** `reach/vouch.rs::source_generates_items` matches an item-level macro (`ITEM_MACRO`, column 0) only.

## A Closed-Selection Check Refused an Empty `[workspace]` Table

**What happened:** `cargo_test/closed.rs::selection_closed` refused any manifest with a `[workspace]` table, so the package's own empty `[workspace]` (the usual way to stop cargo's parent search) lost its `Kept` origin in the job-level fixture. The host's `loom check integration-verify` caught it; the test skips inside a stage session.

**Why:** the table was read as "this package belongs to a workspace".

**Prevention:** a package manifest whose `[workspace]` has `members` and `default-members` absent, empty or only `.` is its own root and closed; its ancestors are not searched. A test that skips inside a stage session is exercised by the host job, so read that result.

**Fix:** `lists_only_itself` in `closed.rs`.

## A Scripted Fixture Rewrite Anchored on Text Inside a String Constant

**What happened:** a Python slice anchored on the first `#[test]` rewrote a test file and cut it in the middle of a string literal, because that text also sat inside a fixture constant.

**Why:** the anchor was plain text, not a position in the code.

**Prevention:** anchor a scripted slice on a line-start pattern (`\n#[test]\nfn`) or use the Edit tool.

**Fix:** the duplicated lines were removed by line range.
