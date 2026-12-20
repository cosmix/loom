# Agy Support Delivery

> agy plan slips: sed, web/dist, waits, briefs

## A Signature Change Swept With sed Missed a Multi-Line Call

**What happened:** `sed 's/job("/job(Provider::Codex, "/'` added the new first argument to every test call of a helper, but a `job(` call whose unit id sat on the next line (`tokens_jobs_tests.rs`, the `codex_row` test) kept the old shape.
**Why:** the pattern assumed the first argument shares the call's line.
**Prevention:** after a signature change to a test helper, `rg -A1` for the helper name followed by `(` at end of line and compile before reporting.
**Fix:** the call was edited by hand.

## A Direct Commit on main Edited web/src Without Rebuilding web/dist

**What happened:** commit `3d7d3271f`, made on main outside the plan, edited `web/src/routes/overview.tsx` and left `web/dist` stale, so the merged tree failed `web_bundle_fresh` and the integration-verify bundle diff.
**Why:** a direct commit on main skipped the bundle rebuild rule that plan stages follow ([plan authoring](plan-authoring.md)).
**Prevention:** any commit touching `web/src` runs `cd web && bun run build` and commits `web/dist` in the same commit.
**Fix:** the bundle was rebuilt and committed.

## Parallel Full-Check Waits Queued a Second Run

**What happened:** several `loom check integration-verify` wait calls were issued in one parallel batch; after the first returned the verdict, the next queued a second full run on the same tree.
**Why:** the wait is the same command as the start, so a parallel batch cannot stop after the verdict.
**Prevention:** wait on a full check with one sequential call at a time and read each result before issuing the next.
**Fix:** none needed; the second run only repeated the verdict.

## A Fix Near the Function Limit Failed the Maintainability Test

**What happened:** the fix for a canonicalize finding (`commands/ask/agy.rs`) and a `saturating_sub` suggestion (`commands/usage/mod.rs`) pushed `ask_with` and `normalize_usage` to 52 lines, which failed `loom/tests/maintainability.rs`.
**Why:** the fix round checked only the touched modules' tests.
**Prevention:** a fix that adds lines to a function near 50 includes `tests/maintainability.rs` in its check.
**Fix:** the two functions were brought back under the limit.

## Briefs Named Fixtures and Test Modules the Tree Does Not Have

**What happened:** a brief named `testkit::agy_invocation()` for a store test, but `testkit` is not a module of `native_worker` (only `#[path]` copies exist); another said `implementers.rs` had a test module to extend, and it had none (the Codex warning test lives in `plan/schema/tests/implementer_tests.rs`, outside the worker's territory).
**Why:** the brief was written from memory of the plan, not from the tree.
**Prevention:** a brief that names a fixture, module or test location checks it with `loom map --find-all` or `rg` first.
**Fix:** the store test built an Agy manifest directly and `implementers.rs` gained an inline test module.

## Contract Signals Said No Scaffold Edits While the Freeze Demanded Them

**What happened:** in four agy stages (`agy-boundary`, `agy-worker-lane`, `agy-accounting`, `agy-quota`) the contract signal said `No scaffold edits: every contract file is already collected`, and the freeze still refused until the writer added `#[cfg(test)] mod` lines to parent `mod.rs` files (and stub files for new modules).
**Why:** the scaffold is derived over writer-chosen `--test` identifiers at freeze time ([the earlier recurrence](dispute-guards-delivery.md)); `cargo test --test` identifiers also need the full module path from `lib.rs`.
**Prevention:** a writer declares each new contract file in its parent `mod.rs` itself; the systemic proposal (a signal text that says so) is in [concerns](../concerns/contract-autonomy-followups.md#contract-signal-and-prompt-text).
**Fix:** each writer added the declarations.

## rustfmt on a mod.rs Rewrites Other Workers' Files

**What happened:** `rustfmt` run on `loom/src/lib.rs` or a `mod.rs` followed the whole module tree and reformatted files other workers owned; with an unresolved `mod` it errored after rewriting owned leaf files.
**Why:** rustfmt formats every module a file declares.
**Prevention:** run rustfmt only on leaf files you own, and `--check` on `mod` files.
**Fix:** each worker formatted only its own leaf files from then on.

## A Test File Loaded With #[path] Selects Zero Tests

**What happened:** `cargo test --lib commands::pressure::agy_tests` selected nothing because `agy_tests.rs` was loaded with `#[path]` from `agy.rs`, so its tests run under `agy::tests`.
**Why:** a `#[path]` module takes the path of its declaring module.
**Prevention:** when a criterion names a module path `X_tests`, declare `#[cfg(test)] mod X_tests;` in the parent `mod.rs` and import the sibling's `pub(super)` items explicitly.
**Fix:** the module was declared in `commands/pressure/mod.rs`.

## Shared Scratch and Test Binaries Collide Between Parallel Workers

**What happened:** a log named `$TMPDIR/t2.log` was overwritten by a sibling's run; a test that re-executes `std::env::current_exe()` (`publication_tests` `crash_child`, the pressure dispatch tests) failed with `No such file or directory` when another worker's build replaced the test binary; an empty `REGEN_FIXTURE` counted as set in `config_api/tests.rs`, wrote to `''` and panicked.
**Why:** `$TMPDIR` and the target directory are shared by every worker of a stage; the fixture check tests presence, not content.
**Prevention:** use a unique log name or the session scratchpad; rerun such a failure alone before treating it as a defect; unset `REGEN_FIXTURE` for verification, and run `oxfmt` on `web/src/api/fixtures/config.json` after a regeneration.
**Fix:** reruns passed.

## Guards That Trip Subagents and Heredocs

**What happened:** a subagent could not run `cargo clippy` or a project-wide `bun run typecheck` or `lint` (the subagent-verify guard blocks them); `cargo check --all-targets` and the `aarch64-apple-darwin` stub build report dead-code warnings but not clippy lints. A Bash heredoc whose text held `stage` and `complete` close together (a prompt sentence) was blocked as a wrapped completion command.
**Why:** the guards match command text and the caller's role.
**Prevention:** run clippy and project-wide gates in the stage's main agent; check one file with `bunx oxlint --deny-warnings <file>`; write long prose with the Write tool, not a heredoc.
**Fix:** the main agent ran the gates.
