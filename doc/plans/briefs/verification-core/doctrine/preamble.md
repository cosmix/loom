# Worker: preamble (topic A: the worker test rule)

Read `doc/plans/briefs/verification-core/common.md` (rules 1, 2, 5 and decision D2.2), then `doc/plans/briefs/verification-core/doctrine/blocks.md`, then this brief. You never spawn subagents and you touch only the files below. Compile and test your own files only; the stage gate runs the rest. Run no git command.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

## Files owned

`loom-hooks/_subagent-preamble.txt`, `AGENTS.md.template`, `CLAUDE.md.template`, `agents/loom-senior-software-engineer.md`, `agents/loom-lead-engineer.md`, `loom/src/native_worker/prompt.rs`, `loom/src/native_worker/prompt_tests.rs`, `loom/src/orchestrator/signals/cache/blocks.rs`, `loom/src/orchestrator/signals/cache/tests.rs`, `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`, `loom/src/orchestrator/signals/tests_doctrine.rs`, `loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs`, `loom/src/hooks/guard/git/commit_filter/mod.rs`.

## Edits

Find each sentinel with `rg -nF` in the file named. Read the passage again, then apply the replacement. Texts T1 and T2 are in blocks.md; texts R6 and R14 to R17 are below the table.

| # | File | Sentinel (find) | Replacement |
| --- | --- | --- | --- |
| 1 | `loom-hooks/_subagent-preamble.txt` | `- Run the tests for the code YOU wrote` | T1 replaces the block from that bullet to the end of the bullet that starts `- A subagent never runs the stage's full gate`. `wc -c` on the block before and after: the new block is 765 bytes and never more. |
| 2 | `loom/src/orchestrator/signals/cache/blocks.rs` | the three `push_str` lines that start at `"- Run the tests for the code YOU wrote, and its module, when you are\n"` | Three `push_str` lines, one per line of the first bullet of T1, each ending in `\n`. The doc comment of `append_no_verify_block` stays. |
| 3 | `loom/src/orchestrator/signals/tests_doctrine_blocks.rs` | the three lines of `BLOCK_A` from `- Run the tests for the code YOU wrote, and its module, when you are` to `  test suite: the stage's gate runs it.` | The first bullet of T1, three lines. The report bullet below it stays. |
| 4 | same file | the doc comment of `BLOCK_A` that says `loom hook run subagent-verify-guard` prefixes it with a hook-only framing line | Delete that sentence. The comment keeps "BLOCK-A - the no-verify rule, verbatim. Every surface except the integration-verify prefix must carry this text byte for byte." |
| 5 | same file, `RETIRED_PHRASES` | the last entry before the closing `];` | Add three entries split with `concat!` as their neighbours are, under the comment `// Retired with loom test: a worker runs its tests through the gate's own runner.` The entries: `concat!("Run the tests for the code ", "YOU wrote")`, `concat!("test their code and ", "module")`, `concat!("Test workers' code and ", "module")`. |
| 6 | `loom/src/orchestrator/signals/cache/tests.rs` | `Run the tests for the code YOU wrote, and its module,` inside `prefix.contains(...)` | R6 (below). |
| 7 | `loom/src/orchestrator/signals/tests_doctrine.rs` | the module doc bullet that names `loom hook run subagent-verify-guard` as a BLOCK-A surface | Rewrite the bullet to name the signal prefixes and the preamble only. |
| 8 | same file | `!iv_prefix.contains("Run the tests for the code YOU wrote")` | `!iv_prefix.contains("Run the tests of the code YOU wrote")` |
| 9 | same file, `block_a_agrees_across_every_surface` | a loop entry that pairs a label with `SUBAGENT_VERIFY_MESSAGE` | Already removed when `gate-boundary` merged (its brief removes the tie). If it is still there, stop and report: the guard's deletion did not merge. |
| 10 | `loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs` | the assertion message text `would be blocked by loom hook run subagent-verify-guard` | `would run a test command the gate refuses or never reads`. Only the message changes. |
| 11 | `loom/src/native_worker/prompt.rs` | the two lines of T2 (native unit prompt, old text) | T2 new text. |
| 12 | `loom/src/native_worker/prompt_tests.rs` | the digest literal in `preamble_bytes_are_stable` (`463a5563a5968a86251e3ec6d5ba5e64ced28513c8cd63dd21384dc9c3ef33f3` at 3d7d3271f) | Run `cargo test --manifest-path loom/Cargo.toml --lib native_worker::prompt`; the assertion's left value is the new digest; paste it. Nothing else in the test changes. |
| 13 | `AGENTS.md.template` | `Run the tests for the code you wrote and its module when` | T2 text for the template. `wc -c` before and after: the file does not grow. |
| 14 | `CLAUDE.md.template`, rule 5, the sentence that starts `Subagents code and report` | `test their code and module when confident it is ready or fixed; never the full suite.` | R14. Edit no other sentence of the template. The template stands exactly at its pinned ceiling (21,767 B at 1d0bfb57d); R14 is 17 bytes shorter than the clause it replaces, so `wc -c` after is at most the number before. |
| 15 | `agents/loom-senior-software-engineer.md` | `Run the tests for the code you wrote and its module when you are confident it is ready; never the whole suite, which the stage's gate runs.` | R15. The file does not grow: `wc -c` before and after. |
| 16 | `agents/loom-lead-engineer.md` | `then run the tests for the sub-system's code and its module; never the whole suite, which the` (the next line starts `stage's gate runs.`) | R16. The file does not grow. |
| 17 | `loom/src/hooks/guard/git/commit_filter/mod.rs`, const `SUBAGENT_GIT` | item 2: `` 2. Run the tests for the code you wrote and its module (`cargo test <filter>`, `` and its second line | R17. Items 1, 3 and 4 stay. |

R6, the needle inside the string (it holds the backticks as written):

```text
- Run the tests of the code YOU wrote with `loom test -- <command>`
```

R14, replacement for the clause of row 14:

```text
test their code with `loom test -- <command>`, never the full suite.
```

R15:

```text
Run the tests of the code you wrote with `loom test -- <command>`; never the whole suite, which the stage's gate runs.
```

R16:

```text
then test the sub-system with `loom test -- <command>`; never the whole suite, which the
```

R17, replacing item 2 (two lines):

```text
2. Run the tests of the code you wrote with `loom test -- <command>` - never the
   full suite, the stage's gate runs it
```

A doc comment or message in the files above that names `subagent-verify-guard` or says a hook blocks a subagent's test run is rewritten the same way. At the end `rg -nF 'subagent-verify' <your files>` finds nothing.

## Pin tests

You own the tests of rows 3 to 12. They change with the text and still assert it in full; no assertion is weakened. `tests_doctrine_prefixes.rs` is not yours and needs no change: the EXCEPTION bullet keeps its first line and its `never as a` line. If `subagent_preamble_routes_iv_full_runs_through_loom_check` fails, the EXCEPTION bullet was changed: restore it.

Plan 1's doctrine contract files (`loom/src/orchestrator/signals/*contract_tests.rs`, frozen) are not yours. For each old phrase of the table run `rg -nF '<phrase>' loom/src/orchestrator/signals/` over them at the stage base; a hit is reported with its file, never edited.

## Commands (scoped)

```bash
rustfmt --edition 2021 --check loom/src/native_worker/prompt.rs loom/src/native_worker/prompt_tests.rs loom/src/orchestrator/signals/cache/blocks.rs loom/src/orchestrator/signals/cache/tests.rs loom/src/orchestrator/signals/tests_doctrine_blocks.rs loom/src/orchestrator/signals/tests_doctrine.rs loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs loom/src/hooks/guard/git/commit_filter/mod.rs
cargo test --manifest-path loom/Cargo.toml --lib native_worker::prompt
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::cache
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::git
cargo test --manifest-path loom/Cargo.toml --lib fs::permissions
wc -c loom-hooks/_subagent-preamble.txt AGENTS.md.template CLAUDE.md.template agents/loom-senior-software-engineer.md agents/loom-lead-engineer.md
```

A size assertion of the `signals` module (`tests_size`, `*_contract_tests` ceilings) may fail until the ceilings worker has run: report it, do not fix it.

## Report

Files changed; `wc -c` before and after for the files that may not grow; the new digest; each sentinel that was gone or reworded by plan 1 and what you did; each hit of an old phrase in a file you do not own (path and line).