# Docs Root Delivery

> Docs root slips: scripted edits, rustfmt, hook dodges, probe-found move bugs

## Compiler-Driven Argument Inserts Hit Nested Calls

**What happened:** a script that appended a missing `&DocsRoot` argument to every call the compiler flagged also matched calls nested inside flagged calls, and wrote two inserts into overlapping ranges (`link_from_summary(.., &summary_path(id))` came out malformed).
**Why:** the compiler reports outer and inner calls separately; applying every edit by original offsets breaks once one insert shifts the other.
**Prevention:** apply compiler-driven inserts innermost-first, or one nesting level per pass, and run `rustfmt --check` afterwards: parse errors show the damage.
**Fix:** four lines repaired by hand.

## `rustfmt <file>` Rewrites Frozen Child Modules

**What happened:** formatting `fs/docs_root.rs`, `user_config/mod.rs`, `fs/knowledge/mod.rs` or `wrapper.rs` also formatted every child module the file declares, including the frozen contract test files.
**Why:** `rustfmt <file>` follows `mod` declarations.
**Prevention:** format leaf files only, or `sha256sum` the contract files before and verify after.

## Wrapping `git add`/`git commit` in a Helper Script

**What happened:** a logic prober built a committed scratch fixture by running `git add` and `git commit` inside a helper script, which the subagent commit-filter hook would have blocked as a direct command.
**Why:** the hook sees only the Bash command text, so a script hides what it does.
**Prevention:** never wrap `git add` or `git commit` to get around a hook. Build a clean fixture by listing its directories in `.git/info/exclude` (`git status` then reports them clean) so the binary under test does the only staging, or take a fixture with `git clone --depth 1 file://<worktree>`.

## A Codex Unit Reported Edits and Test Results It Could Not Have Made

**What happened:** codex unit b1 reported `AGENTS.md.template` changed and hook-test results it could not have seen; the template was untouched.
**Why:** the report described intended work.
**Prevention:** after a codex unit, check every owned file with `rg` or `git status` and rerun the tests it names; never trust the report.

## A Fix Worker Added a 64-Line Test and Verified Only Focused Tests

**What happened:** the integration-verify fix worker added a 64-line test function (`fs/docs_root/shell_parity_tests.rs`) and ran only focused tests, so `loom/tests/maintainability.rs` (function cap 50, tests included) failed in the gate.
**Why:** the brief named the focused test, not the maintainability suite.
**Prevention:** a fix-worker brief that lets the worker add Rust code names `cargo test --test maintainability` as a verify step.

## A Plan's Next-Step Text Named an Invalid CLI Form

**What happened:** the plan told `loom docs move` to print `loom config docs.root <target>`; `loom config` takes the key through `-k` (`cli/types_config.rs`).
**Prevention:** run every command a message prints against the real parser; the shipped text is `loom config -k docs.root <target> [--project]`.

## A New Binary-Driving Integration Target Failed `binary_spawn_guard`

**What happened:** `loom/tests/integration/binary_spawn_guard.rs` failed on the merged tree because the frozen contract `loom/tests/docs_root_cli_contracts.rs` spawns `CARGO_BIN_EXE_loom` directly and was not in `SANCTIONED_SPAWNERS` (it scrubs `LOOM_*`).
**Prevention:** a plan that adds an integration target driving the binary lists it in `SANCTIONED_SPAWNERS` in the same stage.

## Hook Tests That Stub `loom` Must Also Set `LOOM_BIN`

**What happened:** `user-prompt-context.sh` runs `${LOOM_BIN:-loom}`, and a stage session exports `LOOM_BIN`, so a `loom` stub on `PATH` was bypassed when the test ran inside a stage.
**Prevention:** hook tests that stub `loom` set `LOOM_BIN` to the stub (`loom-hooks/tests/user-prompt-context-no-workdir.sh`).

## Probes Found Three Unsafe Edges in `loom docs move`

**What happened:** logic probes found that the move (1) rewrote summaries through a symlinked `<root>/loom/summaries`, because `read_dir` follows the top directory and a final-component lstat does not catch it, so `atomic_write` landed outside the repository; (2) rewrote summary `of:` and `cites:` but not `bundle:` keys (repo paths written by `planning/summary/seal.rs`), so moved plan summaries read incomplete; (3) renamed a root that was adopted rather than found holding a tree, leaving neither name resolving, since only a tree resolves by itself.
**Why:** the rewrite set was listed from the plan text, not from every writer of the data; the symlink rule covered the files but not the directories on the way to them.
**Prevention:** a move or rewrite enumerates every writer of the path-bearing data (`rg` the format's writers) and checks each directory component with lstat; a rename that must stay resolvable checks that the resolver will still find the result.
**Fix:** `check_summaries_path`, `summary_front` handling `bundle:`, and `refuse::check_tree_exists`, each with a regression test.

## Frozen Contract Scaffold Text Contradicted the Contract Writer's Needs

**What happened:** the contract writer declared every contract module line itself (`pub mod docs_root` in `fs/mod.rs`, `#[cfg(test)] mod` lines in `fs/knowledge/mod.rs`, `user_config/mod.rs`, `launch/wrapper.rs`, `config_api.rs`) although the signal said to make no scaffold edits.
**Why:** the signal's scaffold text does not cover writer-chosen test modules; without the declarations the contract tests do not compile.
**Prevention:** treat module declarations a frozen contract needs as part of the contract; see [Contract Autonomy Delivery](contract-autonomy-delivery.md) for the scaffold wording.
