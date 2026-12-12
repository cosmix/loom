# Brief: pinned-tests

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Plan: PLAN-loom-priority-fixes, stage `bash-guard-parse-interest` (item 11). Worker `pinned-tests`, `loom-software-engineer` (sonnet). You start after `parse-interest` returned. Read the stage prose (`stage.md` in this directory), sections Design and "Planned edits of pinned tests". Load `Skill(skill="loom-skills", args="loom-testing")` if you need test patterns.

## Why you, not Codex

The entry tests and the poll-guard test run through fixtures (`Fixture::new`, a spawned guard entry) that a Codex worker cannot run, and two shell scripts need their syntax and logic checked by hand. You also converge any failure that the `parse-interest` unit left in `hooks::guard::`.

## Files you own (write)

- `loom/src/hooks/guard/tests/entry.rs`
- `loom/src/hooks/guard/discipline/poll_guard/tests.rs`
- `loom-hooks/tests/prefer-modern-tools-quoted-payload.sh`
- `loom-hooks/tests/worktree-isolation-quoted-payload.sh`
- `README.md`

## Read-only

Everything else. `loom/src/hooks/guard/registry/interest.rs` and `entry.rs` belong to `parse-interest`: if they are wrong, report it instead of editing them. The frozen contract `loom/tests/bash_guard_parse_interest_contracts.rs` is never edited.

## Interfaces pinned

`registry::interest::blocks_on_unparsed(name, text)` and `entry::run_guard` / `entry::run` as described in the stage prose: a guard whose `check` returns `Err(Unparsed)` exits 0 silently unless `blocks_on_unparsed(guard.name, command)` holds, then `[<guard>/unparsed]` and exit 2. An unregistered name has interest `Never`.

## Steps (dependency order, each with its acceptance)

1. `tests/entry.rs`: `an_unparsable_command_blocks_naming_the_reason` builds a guard named `test-guard` (helper `guard(check, on_bad_payload)` at line 41), which is now `Never`. Add a helper `named_guard(name, check, on_bad_payload)` (or a name parameter) and change the test to the registered name `git-add-guard` with the command `git status 'open`, expecting the same message under the tag `[git-add-guard/unparsed]`. Add tests: `echo 'open` through `git-add-guard` exits 0 with empty stderr; `git status 'open` through the name `poll-guard` exits 0 (a `Never` row); a command holding a dollar-single-quote and an unterminated quote blocks under `git-add-guard`. Leave every other test and the `test-guard` helper uses unchanged. Acceptance: `cargo test --manifest-path loom/Cargo.toml --lib -- hooks::guard::tests::entry`.
2. `poll_guard/tests.rs`: `an_unparsable_command_is_refused_as_unparsed` (around line 355) becomes `an_unparsable_command_is_allowed`: same setup, `assert_eq!(code, 0)` and `assert!(err.is_empty())`. Acceptance: `cargo test --manifest-path loom/Cargo.toml --lib -- hooks::guard::discipline::poll_guard::`.
3. `loom-hooks/tests/prefer-modern-tools-quoted-payload.sh`: the block under "Unterminated quote" (lines 88 to 100) expects exit 0 and empty stderr from `prefer-modern-tools` for `grep -rn "pat src/`; rewrite the heading comment, the variable messages and the condition (`UNPARSED_CODE -ne 0 || -n "$UNPARSED_ERR"`) so a failure prints the actual exit and output. Keep Bash 3.2 syntax. Acceptance: `bash -n loom-hooks/tests/prefer-modern-tools-quoted-payload.sh` and, when `loom/target/debug/loom` exists, `bash loom-hooks/tests/prefer-modern-tools-quoted-payload.sh`.
4. `loom-hooks/tests/worktree-isolation-quoted-payload.sh` (lines 130 to 132): the case `cat "../../foo` now allows because `worktree-isolation` is `Never` on an unparsable command. Use the script's existing allow helper (open the file and find it; `expect_allow` or the equivalent) and change the comment to say the guard fails open on a parse failure and the sandbox backs it; keep the parsed `cat "../../foo"` block case. Acceptance: `bash -n` on the file and, when the binary exists, `bash loom-hooks/tests/worktree-isolation-quoted-payload.sh`.
5. `README.md`: in the paragraph that begins "A name without an extension is a guard built into the binary", replace "and block a command they cannot parse with exit 2 and a `[<name>/unparsed]` line" with: a blocking guard refuses a command it cannot parse, with exit 2 and a `[<name>/unparsed]` line, only when the command can reach one of that guard's blocks; `worktree-isolation` and the advisory guards allow it. Change nothing else in the paragraph.
6. Run the whole module and consumer set once and fix what your files cause: `cargo test --manifest-path loom/Cargo.toml --lib -- hooks::guard:: parser::shell_lex::`. A failure in a file you do not own is reported, not edited.

## Patterns

- `tests/entry.rs::invoke` and `guard` for the existing way to run a guard through `run_guard`.
- `poll_guard/tests.rs::an_unparsable_command_is_refused_as_unparsed` for the entry call with a `Fixture` context.

## Traps

- `loom-hooks/tests/_loom_hook.sh` locates `loom/target/debug/loom` and skips the script when it is missing (it does not build); a skip is not a pass, so say in the report whether the scripts ran.
- Tests that stay unchanged because their commands name `git`, `stage` and `complete`, or `loom`: `loom/tests/hook_run_contracts.rs`, `git-add-guard-quoting.sh` A5, `loom-control-complete.sh`, `loom-control-tokenized-prefilter.sh`, `commit-filter-quoted-payload.sh` (m), `relay_guard/tests.rs:283`. Do not touch them.
- Mistakes entries that apply: `doc/loom/knowledge/mistakes/plan-authoring.md` "A plan changed behaviour that unlisted frozen tests pin": if you find another test pinning the old unparsed behaviour, report it with its path instead of guessing an edit.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib -- hooks::guard:: parser::shell_lex::
bash -n loom-hooks/tests/prefer-modern-tools-quoted-payload.sh
bash -n loom-hooks/tests/worktree-isolation-quoted-payload.sh
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/hooks/guard/tests/entry.rs loom/src/hooks/guard/discipline/poll_guard/tests.rs
```

## Report

Files changed; check results (which shell scripts ran or skipped); any other pinned test found; anything unresolved.
