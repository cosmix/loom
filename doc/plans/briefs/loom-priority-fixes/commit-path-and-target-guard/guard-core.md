# Brief: guard-core

Stage `commit-path-and-target-guard` of `doc/plans/PLAN-loom-priority-fixes.md` (Target Guard without the knowledge carve-out). Unit tier: codex astra, algorithmically hard, effort xhigh, 3 file-sized changes (hook, `record.rs`, `evaluate.rs`). Read the stage prose "Design 1" and the INVARIANTS line first if you can; this brief restates what you need.

## Rules you must follow (quoted; you have no CLAUDE.md and no skills)

- No git commands, no `.loom/` paths, no `loom memory`, no `loom stage ...`. The orchestrator commits.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run NO tests that build git fixtures (a later Claude worker runs them). `cargo fmt` is allowed on your files only: `rustfmt --edition 2021 <your .rs files>`.
- Production files stay under 400 lines, functions under 50 lines. After formatting leave a 10 percent margin. `loom/src/git/target_guard/mod.rs` (390 lines) and `text.rs` belong to the sibling `docs-sync`: do not edit them.
- No placeholders, stubs, TODO markers or commented-out code. No mention of any AI tool in code or comments. Comments state non-obvious constraints only.
- A CLI placeholder in a rustdoc comment goes in backticks. Literal braces inside `format!` are doubled. Do not edit any test file or any file not listed under "Files you own".
- Shell hook: `#!/bin/sh`, POSIX only, runs on macOS (BSD tools). No Bash-only syntax.

## Files you own (write)

- `loom-hooks/git-reference-transaction-hook.sh`
- `loom/src/git/target_guard/evaluate.rs`
- `loom/src/git/target_guard/record.rs`

## Read-only

`loom/src/git/target_guard/attestation.rs` (`ledger_steps`, `LedgerStep`, `append_attestation`), `loom/src/git/target_guard/mod.rs` and `text.rs` (written by `docs-sync`: the `HoldReason::Unattested` doc and the empty-path wording), `loom/src/git/merge/control_paths.rs` (`changed_paths`, `is_control_path`, `hooks_dir_prefix_checked`, its NUL-separated listing), `loom/src/git/runner.rs` (`run_git`, `run_git_checked`), the frozen contract `loom/tests/target_guard_gap_contracts.rs` (may not exist yet: never create or edit it), every test file. Test files that pin the old behaviour are rewritten later by another worker; do not touch them, so `cargo check --all-targets` may fail in test code that names `unattested_paths`-era behaviour only through assertions, not through symbols. If a test file fails to COMPILE because of a symbol you removed, report it.

## Interfaces pinned

- `HoldReason::Unattested { from, to, paths }` keeps its shape; `paths` may be empty. Do not add or rename variants or fields.
- The hook's refusal text is unchanged (tests pin it): `loom: refusing to move <ref> from loom session <id>: this session cannot record the move for the operator. Loom merges your stage branch into the target after 'loom stage complete'; a move made outside loom holds every merge until the operator reviews it.`
- `refs_text` signature: it loses its docs-root parameter; callers are inside `record.rs`.

## Steps

1. Hook (`git-reference-transaction-hook.sh`). Delete the `allow` variable, the `"allow "*)` case in the refs-reading loop, and the whole `knowledge_only` function with its comment. The final branch of the loop becomes: `elif ! append attest && [ -n "$LOOM_SESSION_ID" ]; then refuse`. Rewrite the header comment: each guarded ref move is appended to the ledger as `attest`/`abort`; a loom session's sandbox cannot write the ledger, so its move of a guarded ref is refused; with no session id and no write access the move is allowed without a line and the daemon holds it. Keep `export GIT_NO_REPLACE_OBJECTS=1 GIT_GRAFT_FILE=...`, the `git rev-parse` calls, `skip`, `refuse`, `append`. Done when `bash -n loom-hooks/git-reference-transaction-hook.sh` passes and no `knowledge`/`allow` word remains.
2. `record.rs`: `refs_text(record)` writes the `REFS_HEADER` line then one `ref <refs/heads/..>` line per key and nothing else. `write_record` stops calling `WorkDir::new(work_dir)?.docs_root()?`; remove the unused `DocsRoot` import. Done when `guarded_refs` still parses `ref ` lines and the crate compiles.
3. `evaluate.rs`.
   - In `chain_gap`, the `None =>` arm after `attested_step`: `let end = gap_end(repo, steps, &at, tip, &visited)?;` then `let count = run_git_checked(&["rev-list", "--count", &format!("{at}..{end}")], repo)?;` (trim, parse as `u64`; an unparsable count is an error `bail!`, which `evaluate` turns into `Unevaluable`). If the count is above zero: `return Ok(Some(HoldReason::Unattested { from: at, to: end, paths: gap_paths(repo, &at, &end) }));` Otherwise `end` is the next commit as today.
   - New `fn gap_paths(repo: &Path, from: &str, to: &str) -> Vec<String>` (module-private, doc comment says it words the message only and never lowers the hold). Use `run_git` (not `run_git_checked`, which trims and decodes lossily) with arguments `log --no-renames -m --name-only -z --format= --ignore-submodules=none <from>..<to> --`. A spawn error, a non-zero status, or any entry that is not valid UTF-8 returns `Vec::new()`. Otherwise split stdout on NUL, drop empty entries, sort, dedup, truncate to `MAX_GAP_PATHS`. Copy the NUL-splitting style from `git/merge/control_paths.rs` but not its error strictness.
   - Delete `unattested_paths` and the `use crate::fs::docs_root::docs_root_for;` import. Keep `changed_paths` (used by `reasons`).
   - `reasons` keeps `changed_paths(repo, accepted, tip)?` for the control-path filter; add one comment line: it is the net endpoint diff on purpose, an attested touch-and-revert of a control path must stay clear.
   - Update the doc comments of `attestation_gap` and `chain_gap`: no knowledge exception, no path condition: a gap holds when `rev-list at..end` is non-empty. Remove the sentence about knowledge stages. Keep the walk bound and the `visited` set untouched.

Done when: `cargo check --manifest-path loom/Cargo.toml --all-targets` is clean for your files (a failure in a test file that you may not edit is reported, not fixed), `bash -n loom-hooks/git-reference-transaction-hook.sh` passes, `rg -n 'knowledge_only|unattested_paths|docs_root_for|allow ' loom-hooks/git-reference-transaction-hook.sh loom/src/git/target_guard/evaluate.rs loom/src/git/target_guard/record.rs` prints nothing.

## Traps

- `--ignore-submodules=none` keeps a `.gitmodules` `ignore = all` from hiding a gitlink change: keep it. `log -m` without `--first-parent`: both parents' diffs are wanted in the message.
- Never move the hold decision onto `gap_paths`: a git failure there must not lower it. The hold depends on the rev-list count only.
- Do not change `ControlPaths`: judging it per commit would hold an operator's attested touch-and-revert of a control path forever.
- `gap_end` already uses `rev-list --ancestry-path`; your count uses the plain `at..end` range on purpose (it counts every commit, including a same-tree merge).
- The hook must keep refusing a session whose ledger append fails for ANY move, including a fast-forward touching only knowledge paths.

## Report

Files changed; the compile result; any test file that no longer compiles and why; anything unresolved. No git commands, no commit.
