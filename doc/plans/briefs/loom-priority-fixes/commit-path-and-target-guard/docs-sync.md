# Brief: docs-sync

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `commit-path-and-target-guard` of `doc/plans/PLAN-loom-priority-fixes.md`. Unit tier: codex terra, effort medium (mechanical deletions, doc rewording and sentence edits whose text this brief states).

## Rules you must follow (quoted; you have no CLAUDE.md and no skills)

- No git commands, no `.loom/` paths, no `loom memory`, no `loom stage ...`. The orchestrator commits.
- Compile with `cargo check --manifest-path loom/Cargo.toml` (library and binary; `--all-targets` will fail in `commands/docs/tests.rs`, which another worker edits after you, so use the plain form). Run no tests. Format with `rustfmt --edition 2021 loom/src/commands/docs/rewrite.rs loom/src/commands/docs/transaction.rs loom/src/cli/types_docs.rs loom/src/git/target_guard/mod.rs loom/src/git/target_guard/text.rs`.
- No placeholders, stubs, TODO markers or commented-out code. No mention of any AI tool. Plain declarative prose in README edits; no em-dash pile-ups, no marketing words.
- Remove what your deletion orphans (an unused import, helper or constant); do not leave `#[allow(dead_code)]`.
- Edit only the files under "Files you own".

## Why

The Target Guard's refs file (`.loom/work/target-guard.refs`) no longer carries an `allow doc/loom/knowledge/` line: the knowledge carve-out is deleted by the `guard-core` unit. `loom docs move` rewrote that line when the docs root moved; with no line there is nothing to rewrite, so the rewrite, its plan step, its help text and its README clause go.

## Files you own (write)

- `loom/src/commands/docs/rewrite.rs`
- `loom/src/commands/docs/transaction.rs`
- `loom/src/cli/types_docs.rs`
- `README.md`
- `loom/src/git/target_guard/mod.rs` (doc comments only)
- `loom/src/git/target_guard/text.rs`

## Read-only

`loom/src/commands/docs/tests.rs` (edited by a Claude worker after you: it still calls `rewrite::guard_refs` today, that is expected), the rest of `loom/src/git/target_guard/**` (sibling `guard-core` writes `evaluate.rs` and `record.rs`; `HoldReason::Unattested` keeps its shape).

## Steps

1. `rewrite.rs`: delete `pub(super) fn guard_refs` (the doc comment line `/// Rewrite the `allow <old>/loom/knowledge/` line of `target-guard.refs`.` goes with it, around line 137). Keep `rewrite_lines` and everything else; if `rewrite_lines` or an import becomes unused because of the deletion, remove it too (check with `rg -n 'rewrite_lines' loom/src/commands/docs`).
2. `transaction.rs`: in the function that builds the plan (the one holding `rewrite::summary_front`, around lines 150-183), delete the `let refs = repo_root.join(".loom").join("work").join("target-guard.refs");` binding and the `plan_one(&mut out, "refs", &refs, refs.clone(), |text| { Ok(rewrite::guard_refs(text, old, new)) })?;` call. The function still ends with `Ok(out)`. Remove any import this leaves unused.
3. `types_docs.rs`: the doc comment of `Move` reads `Rewrites .gitignore, retrieval prose roots, summary front matter and the target-guard knowledge allowance; never commits.` Change it to `Rewrites .gitignore, retrieval prose roots and summary front matter; never commits.` (reflow the lines of that doc comment; keep the first two doc lines as they are).
4. `README.md`, three edits, each anchored by its exact text:
   - In the `loom docs move <root>` paragraph (starts `` `loom docs move <root>` renames an existing tree ``), change `` the `of:`, `bundle:` and `cites:` paths in summary front matter, the `target-guard.refs` knowledge allowance, and stale knowledge rules `` to `` the `of:`, `bundle:` and `cites:` paths in summary front matter, and stale knowledge rules ``.
   - In the command table, the line `loom stage commit <stage-id> -m <message>` ends its trailing comment with `wait with `loom request status <id> --wait 90``. Append, inside the same comment: `; outside a session it commits in-process only from a shell that can read `.loom/work/user.token``.
   - In the paragraph beginning `A session does not run `git commit`.`, add at its end two sentences: `A session whose environment has a session id but no scratch directory is refused, and the in-process commit of the operator's shell needs a readable `.loom/work/user.token`, which no session can read. Clearing the session id does not substitute for it.`

Done when `cargo check --manifest-path loom/Cargo.toml` is clean, `rg -n 'guard_refs|target-guard.refs|knowledge allowance' loom/src/commands/docs/rewrite.rs loom/src/commands/docs/transaction.rs loom/src/cli/types_docs.rs README.md` prints nothing (README line about the refs file is the only one that used the phrase), and `rustfmt` leaves no diff.

5. `loom/src/git/target_guard/mod.rs`: reword the module doc (lines about "an unattested change outside `doc/loom/knowledge/`") to "an unattested move" and the `HoldReason::Unattested` doc to: attestation is required and no ledger line covers `from`..`to`; `paths` names at most 20 changed paths and may be empty. The file is 390 lines now: do not change line counts upward.
6. `loom/src/git/target_guard/text.rs`: in `Display for HoldReason`, an `Unattested` with empty `paths` writes `unattested move <short from>..<short to> (commits with no net path change)`; with paths the output is byte-for-byte unchanged (`unattested move {}..{} touching {}`).

## Traps

- `tests.rs` of the docs command still names `guard_refs`: it is not yours and is fixed after you. Do not edit it.
- The word `refs` also names an unrelated plan-file field in other README paragraphs; edit only the three anchors above.
- Do not touch `doc/loom/knowledge/**`.

## Report

Files changed; the compile result; anything unresolved. No git commands, no commit.
