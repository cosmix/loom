# Contract Autonomy Delivery

> Bypass

## The Chain Check Read Attributes by Position and Refused by Deny-List

**What happened:** `#![r#cfg(not(test))]`, `#![/**/cfg(..)]` and `#!/**/[..]` passed the contract chain check, so an implementer could compile the frozen contract out under `cfg(test)` while a same-named shadow test passed. The review found it as the critical finding of the integration-verify round.

**Why:** the check read an attribute's path positionally (`named_child(0).named_child(0)`) and refused inner attributes with `starts_with("cfg")`. tree-sitter extras (comments) shift positional children, raw identifiers change the path text, and tree-sitter-rust 0.24 lexes `#!/**/[..]` at a file's start as a shebang node. The contract tests and mutations covered only plain spellings.

**Prevention:** read tree-sitter nodes by kind or field, never by position; normalise `r#` per path segment; treat an unreadable path or a shebang in a chain file as refused; test the evasive spellings beside the plain ones. An allow-list fails closed where a deny-list does not (an open suggestion: inner attributes are still deny-listed while outer ones are allow-listed).

**Fix:** `verify/contracts/collection/rust/items.rs` and `chain.rs::file_problems`; detail in [contract-collection](../architecture/contract-collection.md).

## Recording Validated the Final Plan While Apply Validated Each Patch

**What happened:** an accepted freeze-refusal verdict that deleted a contract and then inserted another on a one-contract stage passed recording and wedged the apply, which refuses the empty intermediate plan.

**Why:** the fix brief said "run the same checks" without naming per-step semantics. The first (opus) fix added the missing checks but validated only the final plan; a failed fix moves up one tier, and the fable fix replayed the patches and ran `schema::validate` after each entry.

**Prevention:** recording-time validation of a multi-patch verdict mirrors the apply's order exactly: replay in array order with `plan::amendment_fields::apply_patch_vec`, validate after each entry, lint only the final plan (the apply never lints, so per-step lints would refuse sequences it accepts). Name the per-step rule in the brief.

**Fix:** `orchestrator/adjudication/verdict_freeze_plan.rs`.

## Names Were Escaped Where Refusing Was the Only Fail-Closed Choice

**What happened:** worktree names with a newline or invalid UTF-8, and host-run log text, reached the adjudication briefing and could split into forged `[loom]`-labelled problem lines.

**Why:** an escaped or lossy name read back as a path can name a different existing (even ignored) file, so escaping cannot fail closed; `problem_lines` splits on newlines, so unquoted run output becomes several lines the judge reads as loom's own.

**Prevention:** refuse such names at the listing source (`changes::listed_name`); record host error, job detail and log text as ONE `run-output:` problem and render it `[run output, unverified]` in a fence. Open siblings of the same class: `fs/safe_fs.rs` error text that interpolates a lossy component, and daemon `Response::Error` text that embeds git stderr (both in [concerns/contract-autonomy-followups.md](../concerns/contract-autonomy-followups.md#freeze-refusal-verdict-and-briefing-gaps)).

**Fix:** `verify/contracts/changes.rs`, `verify/contracts/refusal.rs`.

## A Worker's One Scoped Check Missed Its Consumers and the Maintainability Test

**What happened:** three misses in one plan. (1) A worker's single check (`verify::contracts::`) left 7 lib tests failing in `commands::stage`, `stage_service` and `host_verify`, which share `verify/contracts/test_support.rs`. (2) The fix round added two functions over 50 lines (`v2_lints/contracts.rs::check_collection` at 53, a 56-line test fn); the gate's `maintainability` test failed and the reviewer caught only one. (3) The main agent edited `verdict_freeze_refusal.rs` mid-wave and omitted a `T: Clone` bound, so a worker's compile failed (E0277) and its tests went unrun.

**Why:** briefs asked for `wc -l` on files, not for the test that counts functions (tests included); a scoped check named the module it edits, not the consumers of a shared `test_support`; a main-agent edit to a shared crate during a wave went unchecked.

**Prevention:** a worker that adds or grows functions runs `cargo test --manifest-path loom/Cargo.toml --test maintainability` as part of its one check; a brief names a check that covers every module whose tests the worker adds and every consumer of a shared test-support file it edits; during a wave, run `cargo check` right after any main-agent edit or defer the edit until every worker returns.

## A Package-Free Fixture Base Detected Cargo and Changed Digests

**What happened:** a `Cargo.toml` added to the shared `contract_worktree` test base made runner-less shell contracts (`host_verify/tests_freeze.rs`) detect `cargo-test`, run cargo in the worktree and change its digest.

**Why:** `resolve_adapter` detects the owning package's runner when `contract.runner` is `None`.

**Prevention:** a fixture whose contract test is a shell command needs a package-free base; `test_support` offers `shell_contract_worktree` beside `contract_worktree`. An empty `.rs` file also fails `cargo fmt --check` (rustfmt wants a newline), so a scratch module needs real content.

## A Relay Absence Test Asserted an Empty Sink

**What happened:** a test of the `relay_verdict` absence notice asserted empty stderr and failed.

**Why:** `emit()` writes the PENDING RELAY text to the same sink.

**Prevention:** assert on the specific notice text with `contains()`, never on an empty relay sink.

## A Worker Table Left Shared Re-Export Files Unowned

**What happened:** the contract-autonomy worker table gave the new filing functions to one worker and their callers to another, but left `stage_service/mod.rs` (the `pub(crate) use` that makes `file_freeze_refusal` reachable) and `commands/stage/adjudicate.rs` (the relay pre-check, which used criterion rules for freeze-refusal verdicts) to nobody. Until the orchestrator assigned both to one worker, the new entry points were dead code outside tests.

**Why:** the table listed the files each feature creates, not the files that must change for a new item to be reachable.

**Prevention:** for each new `pub(crate)` item, the ownership table names the module file that re-exports it and each dispatcher that must route the new kind; a private `mod` needs its re-export in the parent (`signals::contract` is private, so `scaffold_line` needed a `signals/mod.rs` re-export).

## Freeze Rebuilt Per Contract, Silently

**What happened:** A freeze of 11 contracts took 8m13s, about 45 s each, with the status surfaces saying `writing contract tests` and the writer's terminal empty. All 11 reports were `build_failed` from one lib test target's compile error, although 8 of the contracts lived in an integration test file that was never compiled. The first fix shared failed builds only for cargo contracts with a resolved target, and only in freezes, which the operator rejected: loom runs on many projects and runners.

**Why:** Three separate causes. `single_test_command` ignored the contract's file from the adapter's first version (af929bc9), so `cargo test <name> -- --exact` built every target and aborted at the first failure. Runners cache no failed compile, so each contract repeated it. Moving freeze to a daemon host job (23ceedb3) took the `Running contract` lines out of the writer's Bash output, and the job wrote no progress until it ended, so nothing showed the work. The first fix was shaped by the one project it was measured on.

**Prevention:** Moving work out of a session into a daemon job must carry its progress to a status surface in the same change. A contract's red verdict must come from compiling its own file: `build_failed` passes a freeze, so an unscoped command lets any other target's compile error pass a misspelt or already green contract. A fix to loom's runner handling is stated and tested over every registered adapter and any contract count, never in terms of loom's own crate.

**Fix:** Target-scoped cargo commands, failed builds shared by a runner-agnostic build key in freeze and completion, per-contract `progress.jsonl` lines and `StageSummary.contract_testing`; see [contract-phase](../architecture/contract-phase.md#where-a-contract-runs).

## A Contract Freeze Refusal Waited on the Operator

**What happened:** In a downstream Rust project, the plan harnessed `src/main.rs` but not `src/<module>/mod.rs`. The contract writer added `mod <module>;`, the freeze's format gate (`cargo fmt --all -- --check`) failed on the missing module file, and the stage could never freeze. The refusal parked the stage `WaitingForInput`. The web UI showed only 'awaiting input'. The writer then asked the operator to choose between two fixes, one naming a command that does not exist (`loom stage amend` has no harness field) and one the relay refuses (a Contract session cannot dispute). Unblocking took several operator commands in a strict order.
**Why:** The contract phase had no automatic path out of a plan defect. A Contract session may not dispute (`relay/matrix.rs`), a refused freeze parks the stage for a human, and harness was the only way to let the writer touch module wiring, but harness freezes what it matches.
**Prevention:** A stage never waits on a human for something loom or an agent can resolve. Deterministic checks guide the agent. A refused freeze is disputed and adjudicated, never parked: the adjudicator either sends a fresh writer back with what to fix or amends the plan's contract setup. A human is reached only after the dispute budget is spent, through one named command. Any new park or block state must name the automatic path that leaves it. Genuine human input stays: an agent's `AskUserQuestion`, `loom stage block`, and an adjudicator rejecting a criterion dispute all mean a person is needed, and loom does not suppress them.

**Fix:** the contract-phase-autonomy plan.

## Frozen Contracts Failed the Stage's Own Lint Because the Freeze Ran Only the Format Gate

**What happened:** 12 disputes and 11 refused freezes in 31 days came from contract files that were frozen and then failed a check of the stage's own acceptance (`cargo clippy -D warnings`, `eslint`, `ruff check`, an `rg` check) or from runner details the planner guessed wrong (a vitest `-t` separator, a missing `cwd`). A frozen file cannot be edited, so the stage could only dispute its own contract.

**Why:** the freeze ran the stage's formatter checks and nothing else, and the planner, writing before any code existed, fixed the test identifier, runner and directory.

**Prevention:** the freeze runs every pure static criterion (formatters, the listed lints, simple `rg`/`grep`) on the writer's files and returns a failure that names a writer file to the live writer session; the writer names `--test`, and `--runner`/`--cwd` where the plan left them open ([contract-phase](../architecture/contract-phase.md#the-freeze-runs-the-stages-static-gates)). A criterion that can only fail after the freeze is a defect in the freeze, not in the stage.

**Fix:** `format_gate.rs`, `choices_validate.rs` and the freeze flags. Compiler-backed lints run at freeze only when every contract compiled, and `tsc --noEmit` never does (vitest transpiles without type-checking), so those still reach completion.

## A Reviewer-Brief Fixture Spawned a Stage-Bound Command Without a Checkout Identity

**What happened:** the contract author for the reviewer-brief hook never ran its fixture against a reference implementation. The fixture lacked `main-checkout-identity.json`, which every pinned-git path requires, so the contract could not pass for a correct implementation (`loom/tests/reviewer_brief_contracts.rs:75`). The stage disputed the contract instead of adding an unpinned fallback to the hook.

**Why:** the fixture built a repository and a work directory by hand and skipped the identity file the pinned git reads.

**Prevention:** a contract fixture that spawns a stage-bound command writes `test_support::write_main_checkout_identity(repo, work_dir)` first, and a contract author runs the fixture once against any implementation that should pass. Never loosen a production trust check (the pinned git) to fit a fixture.

## Integrity Events From Tests Added Inside an Assertion Statement's Span

**What happened:** a fix worker added tests in the middle of `reviewer_brief_tests.rs`, inside a span the statement extractor reads as one long assertion statement, and the integrity gate raised a `TI-edit` event for pure additions.

**Why:** the lexical extractor runs an assertion statement across later tests when a bracket stays open, so inserting text inside it changes the statement.

**Prevention:** add new tests in a new child test file declared at the top of the existing test module (`#[path] mod ...`), or at a point no extracted statement spans, and run `loom stage review integrity <stage-id>` after every test edit. Here the file was restored and the tests moved to `reviewer_brief_budget_tests.rs`.

**Fix:** the statement scanner lexes with `verify/lexical`, so an open bracket inside a comment or literal no longer stretches a statement across later tests.

## Dispute Round Slips: Lost Notices, Superseded Reasons, Self-Cancelling Trials, Stale Reviews

**What happened:** in one run, two disputes judged back to back left one notice, so the next session could not explain a modified frozen file; the first of two accepted disputes was archived as superseded; seven reruns of `loom check --contracts --replacement` each cancelled the previous trial; and an accepted contract replacement made the latest review round stale, costing a third review round and a full gate run.

**Why:** each notice writer truncated the stage's feedback file; the review reason was replaced instead of joined; the trial's own overlay of the frozen file changed the worktree digest that `state_matches` compared, so the rerun could not join the request it followed; and the change fingerprint hashed frozen files, which the daemon's own write changes.

**Prevention:** state shared between the filings of one round accumulates and is cleared by the first filing of the next round, never by each writer. A wait key must not include a value the waited-for job itself changes. A gate that hashes a file the daemon writes needs a rule for that write. Behaviour: [stage-exit-recording](../architecture/stage-exit-recording.md#verdict-delivery-to-the-next-session).

**Fix:** per-round accumulation with a clear on the first filing, joined review reasons, a trial rerun that skips the digest comparison, and a frozen-file cover in the review gate.

## A Frozen Contract Test Was 53 Lines, Over the 50-Line Function Limit

**What happened:** the frozen contract `artifacts_cli_fields_parse` (`cli/artifacts_field_contract_tests.rs`) failed the function-length ratchet in `tests/maintainability`: rustfmt expands an argv array to one element per line, which took the test to 53 lines.

**Why:** the contract was written without running the maintainability test after rustfmt.

**Prevention:** contract authors run the maintainability test on the formatted contract file and keep each function under 50 lines (a small `stage_command` helper builds the argv). A contract that fails it is disputed with a replacement, as this one was (41 lines).

## Contract Test Names Joined With a Space Matched No Vitest Test (2026-12-02)

**What happened:** a contract freeze reported names as `describe it`; vitest 5 full names join them with ` > `, so the anchored `-t` filter skipped every test.

**Why:** the join was assumed.

**Prevention:** confirm each name with `bunx vitest run <file> -t '^<name>$'` and see it run before freezing.

**Fix:** names passed in the runner's form.

## A Stage Base Declared a Module File It Did Not Hold

**What happened:** the base had a `#[path]` declaration whose file arrived in a later commit that was not an ancestor of the stage branch, so `cargo fmt --check` and every lib test build failed on the base and the contract freeze was disputed.

**Why:** the declaration and the file it names were committed separately.

**Prevention:** commit a `mod` or `#[path]` declaration together with its file, and compile the commit a run will branch from before `loom run`.

**Fix:** merge or restore the file on the stage branch.
