# Remediation Delivery

> Code-quality remediation: weak tests, test environments, orchestration slips

## A Test Rewrite Weakened Guard Assertions to a Bare toThrow()

**What happened:** a rewrite of `web/scripts/bundle-check.test.mjs` turned message matchers into bare `toThrow()`; deleting the `forbidModules` guard still passed because a later `TypeError` satisfied it, and one test skipped when `dist/.vite/modules.json` was absent.

**Why:** the brief said to add no assertion about wording, and the worker applied that to existing guards.

**Prevention:** a brief that rewrites a test file requires an equal or stronger replacement for every assertion whose message still exists; prove each guard test fails with its guard removed.

**Fix:** matchers and exact stderr restored.

## A Wake-Up Test Passed With the Wake Disabled

**What happened:** the accept-loop test passed with `wake()` a no-op because the running poll timed out inside the stop budget.

**Why:** the budget exceeded the time left on the fallback.

**Prevention:** for a wake-versus-timeout test, use a budget shorter than the remaining backstop and fail it once by disabling the wake.

**Fix:** `web_server/serve_tests.rs`.

## A Real-File Test Selected the Ledger Row Kind the Plan Was Emptying

**What happened:** a lib test unwrapped the first `file` row of `loom/maintainability-baseline.txt`; retiring every file row made the suite panic, found only by integration-verify.

**Why:** the stage that emptied the section did not run the test that reads the real ledger.

**Prevention:** a test reading a real ratchet file takes any row kind; a stage that edits such a file runs its readers.

**Fix:** `verify/integrity/ratchet_diff_tests.rs`.

## A Hand-Made Test TMPDIR Under umask 002 Failed 15 Tests

**What happened:** `native_worker` and landing tests refused the scratch root as writable by others.

**Why:** command scratch requires a root only its owner can write.

**Prevention:** `chmod 700` any test TMPDIR; keep the default TMPDIR for `--lib`, and never put it under `/run`.

**Fix:** a 0700 directory under `$LOOM_SCRATCH_DIR`.

## Orchestration Slips in the Remediation Stages

**What happened:** a subagent ran `git mv ... || mv` and staged a rename in the shared index; a reviewer was awaited with no `loom subagents watch` and the session idled; the one `loom check` was launched in the background, refused, and not rerun before a review round, so the full check was refused for the rest of the stage; `loom memory note` calls were looped with stdout redirected and most were lost; heredoc edit scripts naming the completion command were refused by the live guards.

**Why:** each skipped a standing rule for a one-off.

**Prevention:** subagents move files with plain `mv`; arm a watch for every wave, reviewers included; run `loom check` in the foreground in the turn that spawns the first reviewer; never redirect a `loom` write, keep a batch of writes under the relay's 32-ticket cap and make it exit 0; write edit scripts with the Write tool; never unset `LOOM_MAIN_AGENT_PID` in a test runner.

**Fix:** tickets are relayed with `loom memory note --help`.
