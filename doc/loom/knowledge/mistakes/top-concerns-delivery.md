# Top Concerns Delivery

> Resolver contracts, crate-name binding, gate and contract slips

## A Resolver Contract Used a Simpler Layout Than the Motivating Call

**What happened:** the contract for own-package paths passed while `loom map --impact dispatch` on loom's own tree still missed `main`: the export walk's cycle guard dropped a module sharing its name with the item it re-exports (`mod dispatch; pub use dispatch::dispatch`).

**Why:** the fixture had a simpler shape than the call the fix was written for.

**Prevention:** a resolver contract copies the exact file layout of the motivating case, and acceptance includes a functional run on the real tree.

**Fix:** integration-verify fixed the walk in `context/resolve/crate_exports.rs`.

## Crate-Name Paths Bound Local Namesakes Until One Rule Decided Them

**What happened:** a library-file fallback for a crate path let later rules bind external names to local namesakes; three review rounds of per-case refusal checks each left a sibling spelling open, and the stage hit the review round cap.

**Why:** an empty file list was what had refused unique-name binding, and the fallthrough to graph-wide lookup was kept beside each new check.

**Prevention:** a path that reaches a library through a crate name decides or refuses among that crate's exposed definitions only. Test every spelling (qualified, `use`, alias, glob, submodule, renamed dependency) against a local namesake, and check any new module-path fallback against the refusal paths in `resolve/bindings.rs` and `rules.rs::placed`.

**Fix:** `context/resolve/crate_exports.rs`.

## A Prompt Kept Stating a Limit the Plan Removed

**What happened:** the resolver began binding own-package and module-qualified calls while the adjudicator briefing still told judges such `reachable` origins can never pass.

**Why:** prompt text states graph limits in prose and no test ties it to the resolver.

**Prevention:** the stage that removes a limitation searches prompts and docs for it in the same change.

**Fix:** the briefing was corrected in integration-verify.

## A Re-Export Line Split a `cfg` From Its `use`

**What happened:** a line inserted between `#[cfg(feature = "source-graph")]` and the `use` it guarded broke the build without default features while every gate stayed green.

**Why:** no acceptance criterion builds loom with `--no-default-features`.

**Prevention:** a plan touching source extraction lists `cargo check --no-default-features` as a criterion. This recurs [Refactor Stragglers](refactor-stragglers.md).

**Fix:** integration-verify restored the pairing.

## Test Setup That Made an Assertion Vacuous or Wrong

**What happened:** a dispute-filing contract used a bare `TempDir` as `work_dir`, so requests were written elsewhere and "nothing written" held trivially; a contract asserted an unresolved `SourceEdge` has an empty `to`, which holds `UNRESOLVED_TARGET`; a contract drove a browser open through a shared helper that implementers then changed.

**Why:** the fixture or field was assumed and never read, and the helper hid the step under test and was not frozen.

**Prevention:** build filing fixtures with `WorkDir::new(tmp).initialize()` and assert the positive path too; read a neighbouring test's assertion helpers first and see each contract fail at its intended assertion; a contract about an intermediate step drives the underlying calls itself.

**Fix:** the three contracts were corrected.

## Waiting on Test Jobs and Builds Wrongly

**What happened:** a shell loop counted lines in the output of a pending test job, which never changes until the command is re-run; a gate run while a fix worker recompiled failed 12 tests with "No such file".

**Why:** pending output is static, and the gate shares `loom/target` with the workers.

**Prevention:** on exit 75 re-run the same test command, one per call. Start the gate only when no worker is building; a failure naming a `(deleted)` test binary is this ([recurrence](planner-drafts.md)).

**Fix:** reran.

## Contract Files Kept the Placeholder's Mode

**What happened:** contract files appeared as empty 0444 files in the worktree, and files written over them kept the mode, so later shell edits and `rustfmt` failed with permission errors.

**Why:** the stage session's sandbox mounts a placeholder at each denied path, and the Write tool preserves an existing mode.

**Prevention:** check the file is empty, write it with the Write tool, then `chmod 644` it; check formatting with `rustfmt --check`.

**Fix:** as in prevention.

## A Scripted Bullet Removal Deleted the Neighbouring Bullets

**What happened:** during distillation a helper that removed list items from a knowledge section dropped the item before the named one, leaving stale entries standing and deleting open ones; the CLI reported each replacement as a success.

**Why:** the backward search for the item's start could not match at the item's own position, and the result was not diffed before moving on.

**Prevention:** after any section rewrite, read `git diff` for the file and confirm the removed lines are exactly the intended ones.

**Fix:** the sections were rebuilt from the committed text.
