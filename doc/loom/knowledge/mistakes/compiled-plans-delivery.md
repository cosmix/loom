# Compiled Plans Delivery

> Units, freeze, guard

## A Plan-Wide Path-Ownership Rule Refused Every Plan With a Skeleton Stage

**What happened:** an authoring draft said no path may be owned by two units anywhere in a plan.

**Why:** a skeleton stage creates a file and a later stage's unit edits it, so every such plan failed.

**Prevention:** state an ownership rule over what can run at the same time: units of one stage without an `after` path, and stages with no dependency path.

**Fix:** the rule in `v2_units.rs::check_entry_overlaps` compares only those.

## A Stage Cannot Rewrite Its Own Plan Into a Schema the Installed Binary Does Not Know

**What happened:** an authoring draft had a stage add new keys to the plan file it was running from.

**Why:** `loom` on `PATH` verifies and reloads the plan, and it rejects unknown keys until the new binary is installed.

**Prevention:** a plan that introduces schema keys carries them in later plans as commented lines behind a marker, and the operator removes the marker after installing.

## The Freeze Ran Networked Provision Over Writer Code's Leftovers

**What happened:** the freeze checkout reran the provision entries after contract code had written ignored files in it.

**Why:** kept-checkout reuse was copied from `--at-base`, where only base code runs.

**Prevention:** before reusing a directory across runs, list who could write it, then decide what may run in it with wider access.

**Fix:** provision runs only in a fresh checkout and cache, recorded by a stamp outside the run's writable set.

## The Commit Guard Asked Git What the Frozen Bytes Should Be

**What happened:** the guard proved a frozen file with `git hash-object --path`; `.gitattributes` and `<git dir>/info/attributes`, both session-writable, let `working-tree-encoding` store a garbled blob that passed.

**Why:** clean filters are chosen by attributes the checked party writes.

**Prevention:** a check on committed content reads the tree entry's mode and blob by id and compares bytes; it runs no filter.

**Fix:** `commit_guard_blob.rs`.

## Ignored Harness Files Were Judged by Comparing `.gitignore` Lines

**What happened:** the first fix compared rule lines and was bypassed by reordering a rule or by index flags.

**Why:** it modelled git's ignore semantics.

**Prevention:** ask git for the effect: `git check-ignore` under the trusted commit's `.gitignore` files in a private repository.

## A Companion Writer's Freeze Was Refused by the Native-Unit Hold

**What happened:** implementers ran beside the writer while `submit_selection` still refused every host job during a native unit, so the freeze became a dispute in the same tick.

**Why:** no stage's gate had a native unit in a freeze test.

**Prevention:** when two agents share a stage, list every stage-wide hold (native units, children, quiet predicates) and decide per agent whether it applies.

**Fix:** a writer is held only by units it owns.

## A New Respawn Path Forgot the Writer Before Charging It

**What happened:** an error in the charge let the next tick launch an uncharged writer.

**Why:** a tick-driven respawn made the drop order matter.

**Prevention:** forget a tracked agent only after its charge or escalation succeeded.

## Briefs Restated the Plan's Rules and Drifted

**What happened:** unit briefs worded the path-claim test, failure text, path normalization and amend collision differently from the plan's settled decisions; workers followed the briefs.

**Why:** the briefs were not checked against the decision text.

**Prevention:** quote the settled decision in the brief, and check each restated rule against what `loom plan verify` does for the same input before spawning.

## A Fix Round Broke Wiring the Brief Did Not Name

**What happened:** a review fix passed a required-wiring method as a function value, breaking the wiring and `reachable` checks.

**Prevention:** a fix brief names the stage's wiring patterns that the edited file must keep.

## Verify and Failure-Text Changes Broke Tests Outside the Edited Module

**What happened:** a new lint turned one warning into two in a `plan_check` fixture that only the impact run caught; a remedy appended to `ClaimFailure.reason` broke exact-equality tests; a rule keyed on the set of stage records changed the meaning of one-record fixtures.

**Prevention:** after changing a verify lint, run every test module that calls plan verify; put remedy text where verify formats the failure and leave the reason stable; when planning a set-keyed rule, search for single-record fixtures.

## A Pinned Skill Block Was Reworded to Save Bytes

**What happened:** trimming `skills/loom-orchestration/SKILL.md` broke a block a test pins verbatim.

**Prevention:** before trimming a skill, check the line against the pinned blocks in `loom/src/orchestrator/signals/tests_doctrine_waiting.rs`.

## Test and Build Habits That Cost a Round

**What happened:** a test pinned `HOME` through `CacheEnv::pin` without `#[serial]` and another read its `HOME`; probes ran `cargo build --tests` in a scratch copy (36 GB) and hit the shared temp quota; `loom test -- cargo test --lib` with no name filter ran the whole suite and timed out; an edit made while a relayed test job was pending lost the before-run; a full gate was started before the review round was clean and held the test slots fix workers needed.

**Prevention:** every test reaching `CacheEnv::pin` is `#[serial]`; brief scratch builds as `cargo test --lib <name>` with `CARGO_PROFILE_DEV_DEBUG=0` and check the quota; pass `--lib` only with `-- <filter>`; rerun a pending job until it prints before editing; start a full gate only when no worker is out and review is clean.

## A Stubbed Observer Callback Was Fired Before It Existed

**What happened:** `web/src/plan/history/timeline.test.tsx` failed under load: `findByRole` resolved on the DOM mutation, before the effect that creates the `IntersectionObserver`, so `intersect?.()` did nothing. A longer wait had been tried first.

**Prevention:** await the callback's registration before firing it; an optional call on a captured callback hides the miss.
