# Brief: converge

Stage `commit-path-and-target-guard` of `doc/plans/PLAN-loom-priority-fixes.md`. Fixture-backed test convergence; Codex runs no fixture tests. You start after the codex units `guard-core`, `commit-gate` and `docs-sync` return; the main agent names their report in your prompt. Read the stage prose first (Design, Residuals, "Planned edits of pinned tests", INVARIANTS).

## Files you own (write)

Tests (yours from the start):

- `loom/src/git/target_guard/evaluate_tests.rs`, `loom/src/git/target_guard/tests.rs`, `loom/src/git/target_guard/memo_tests.rs`, `loom/src/git/target_guard/text_tests.rs`
- `loom/src/commands/stage/commit/tests.rs`, `loom/src/commands/docs/tests.rs`
- `loom/tests/target_guard_contracts.rs`, `loom/tests/target_ref_hook_contracts.rs`, `loom/tests/target_ref_hook_refusal_tests.rs`
- `loom/src/orchestrator/core/merge_lifecycle_e2e_tests_guard_contracts.rs`
- `loom/src/orchestrator/terminal/launch/tests_confinement_target.rs` (comment only)

Codex-written files, handed to you when the units return. Edit them only to make a failing test or contract pass, and keep the design: `loom-hooks/git-reference-transaction-hook.sh`, `loom/src/git/target_guard/{evaluate,record,mod,text}.rs`, `loom/src/commands/stage/commit.rs` (its `native_gate_tests` module is yours to rewrite; the production part only for a failing test), `loom/src/commands/stage/commit/operator_proof.rs`, `loom/src/relay/emit.rs`, `loom/src/commands/docs/{rewrite,transaction}.rs`, `loom/src/cli/types_docs.rs`, `README.md`.

## Read-only

The frozen contracts `loom/tests/target_guard_gap_contracts.rs` and `loom/tests/commit_gate_contracts.rs`: never edit them. If one cannot pass for a reason no implementation can change, report it; the main agent disputes it.

## Steps

1. Compile everything: `cargo check --manifest-path loom/Cargo.toml --all-targets`. Fix compile errors in the codex files (they are expected only in `commands/docs/tests.rs`, which still names `rewrite::guard_refs`, and in tests that name removed behaviour).
2. Flip the pinned tests as the stage prose table lists:
   - `evaluate_tests.rs`: `an_unattested_knowledge_only_change_is_accepted` becomes `..._is_held` (`Unattested` naming `doc/loom/knowledge/x.md`); `knowledge_gaps_between_attested_steps_are_walked_to_the_tip` becomes held at the first knowledge gap; in `malformed_and_dangling_ledger_lines_are_skipped`, `a_ledger_of_resets_does_not_cycle` and `a_knowledge_commit_after_a_reset_and_its_undo_is_accepted` the final commit is attested with the file's `attest` helper (`attest(&repo.work, &from, &to)`) so the walk reaches the tip through the ledger, and the expected state stays `Clear`. New tests: an unattested commit plus its revert is held with the reverted path named; a same-tree merge of a commit onto the accepted tip is held naming that commit's path; an unattested empty commit (`git commit --allow-empty`) is held with an empty path list; `an_attested_control_touch_and_revert_is_clear` (both commits attested, `.claude/settings.json` added and removed, `Clear`); `attestation_off_control_pair_is_a_stated_residual` (same pair, no hook installed so attestation is off, `Clear`).
   - `memo_tests.rs`: after the ledger is repaired, attest `k` so the repaired evaluation is `Clear` through the ledger.
   - `tests.rs`: expected refs text has no `allow` line. `text_tests.rs`: one case for the empty-path wording `unattested move <from>..<to> (commits with no net path change)`; the existing case stays.
   - `target_guard_contracts.rs`: `unattested_knowledge_only_move_is_accepted` -> `unattested_knowledge_only_move_is_held`, asserting an `Unattested` reason naming the knowledge path. `target_ref_hook_contracts.rs`: reword the module doc; `sandboxed_session_knowledge_only_commit_is_allowed` -> `..._is_refused`: non-zero exit, tip unchanged, stderr holds `loom: refusing to move`. `target_ref_hook_refusal_tests.rs`: reword the module doc (no knowledge-only test); the cases stay refusals.
   - `merge_lifecycle_e2e_tests_guard_contracts.rs`: module doc line 3; `knowledge_only_commit_lets_merges_continue` -> `unattested_knowledge_commit_holds_merges`: `guard(&mut orchestrator)` is `Some`, `try_auto_merge(ID)` is false, the stage stays unmerged.
   - `commands/docs/tests.rs`: delete `guard_refs_rewrite_changes_only_the_knowledge_allowance`; `move_rewrites_summaries_and_guard_refs` keeps the summary half and drops the refs file and its assertion (rename it `move_rewrites_summaries`).
   - `tests_confinement_target.rs`: reword the comment at the `STAGE_FILE` constant: the stage file lies outside the knowledge prefix and the guard holds any unattested move regardless of path. Comment only; this test needs a nested sandbox and skips where it cannot run, so do not run it.
3. Commit-gate tests. In `commit.rs` `native_gate_tests`: `cli_commit_refuses_before_hooks_in_both_modes` keeps both modes: `Operator` without a token refuses with the token text and `NoScratch` with its text, neither mentioning native workers and no hook running; add a case where a readable token plus a seeded worker reaches `running native Codex workers`. In `commit/tests.rs`: `operator_mode_calls_commit_staged_in_process` first writes a non-empty `.loom/work/user.token` (0600) into the fixture (state root `temp/.loom/work`); add `no_scratch_commit_is_refused_before_hooks`; add unit tests of `require_operator_token`: a main checkout with a token passes; a worktree whose `.loom/work` is a link to the main state root passes (build the link with `crate::git::ensure_work_symlink(worktree, repo_root)`); no file refuses; an empty file refuses; a worktree whose `.loom/work` is replaced by an empty directory refuses; an unreadable file (mode 000) refuses (skip when running as root). Tests use a `TempDir` state root, never the real one. The message-validation tests (`an_empty_message_is_refused` and the three after it) need no edit: the message check runs first.
4. Run, from the repository root, the scoped tests and fix failures: `cargo test --manifest-path loom/Cargo.toml --lib -- git::target_guard:: commands::stage::commit commands::docs:: relay::emit orchestrator::core::merge_lifecycle_e2e_tests` and `cargo test --manifest-path loom/Cargo.toml --test target_guard_gap_contracts --test commit_gate_contracts --test target_guard_contracts --test target_ref_hook_contracts --test target_ref_hook_refusal_tests --test target_ref_hook_tests`. A contract failure is a bug in the implementation unless the contract is unsatisfiable by any implementation (report that instead of editing).
5. Run `rg -n 'knowledge_only|unattested_paths|allow doc/loom|guard_refs|docs_root_for' loom/src loom/tests loom-hooks` and handle every hit left in your files; report hits elsewhere.
6. Format only the `.rs` files you changed: `rustfmt --edition 2021 <files>`. Then `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings` on the changed crate.

## Traps

- Tests run as the invoking user and can write a token file: use a `TempDir`, never the real state root.
- Test functions stay under 50 lines; `evaluate_tests.rs` is 355 lines and has no cap (test file), but split a case that grows past 50 lines into helpers.
- `serial_test`: follow the file you edit.
- `doc/loom/knowledge/mistakes/plan-authoring.md` "A plan changed behaviour that unlisted frozen tests pin": the sweep in step 5 is the guard.
- A codex-written production file may exceed the 400-line cap after `rustfmt`; split it rather than compress.

## Report

Files changed (codex files included, each with why); each command's result; surprises; anything unresolved. Record your own mistakes with `loom memory note`; the stage's `stale-knowledge:` notes are written by the main agent.
