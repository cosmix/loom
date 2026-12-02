# removals / C4b: flat knowledge layout, baseline recovery command, shell-setup migration, token alias (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Leave 10% under the size limits. Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`; errors in files you do not own come from a wave-mate.

## Goal

Code that only repairs, upgrades or tolerates state an older loom wrote is deleted: the flat knowledge layout upgrade, `loom knowledge recover-baseline` (an operator migration for knowledge sessions launched before baselines were recorded), the `loom completions --migrate` flag, and the `read_auth_token` alias. A re-export comment that calls itself back-compat is reworded.

## Files owned

- `loom/src/fs/knowledge/types.rs`, `loom/src/fs/knowledge/dir.rs`, `loom/src/fs/knowledge/mod.rs`, `loom/src/fs/knowledge/tests_dir.rs`
- `loom/src/commands/knowledge/**`: edits to `sync.rs`, `annotate.rs`, `check.rs`, `mod.rs`, `tests.rs`, `tests_sync.rs`, `bootstrap/mod.rs`; delete `recovery.rs` and `tests_legacy.rs`; create `tests_update_target.rs`
- `loom/src/verify/completion/knowledge_baseline.rs`; `loom/src/verify/completion/knowledge.rs` (only its `#[cfg(test)]` module, step 1)
- `loom/src/cli/types_memory.rs`, `loom/src/cli/types_runtime.rs`, `loom/src/cli/dispatch.rs`
- `loom/src/completions/install.rs`
- `loom/src/git/worktree/mod.rs`
- `loom/src/daemon/server/tokens.rs`, `loom/src/daemon/server/mod.rs`, `loom/src/daemon/mod.rs`, `loom/src/commands/status/ui/tui/daemon_client.rs`
- `skills/loom-usage/SKILL.md`, `skills/loom-plan-writer/references/plan-template.md`, `skills/loom-plan-writer/references/bookend-stages.md` (step 2: delete the clause about a flat-to-hierarchical upgrade; the sentence otherwise stays)

## Read only

`loom/src/verify/completion/knowledge.rs` (outside its test module): `no_session_recovery` (line 32) stays, because `commands/stage/knowledge_complete.rs:63,196` and `host_verify/child_complete.rs:116` use it for a knowledge stage with no session, and its text names `loom stage retry`, `--no-verify` and `--force-unsafe`, never `recover-baseline`. `check_against` and `check_session` stay. `loom/src/verify/transitions/persistence.rs` `save_stage` alias: leave it and its callers alone.

## Steps

1. Baseline recovery command. Delete `commands/knowledge/recovery.rs` (the function `recover_baseline`, the private `recover`, its one test) and `pub mod recovery;` at `commands/knowledge/mod.rs:9`. Delete the variant `KnowledgeCommands::RecoverBaseline` (`cli/types_memory.rs:56-63`) and its arm (`cli/dispatch.rs:30-32`). In `verify/completion/knowledge_baseline.rs` delete `pub(crate) fn recover` (lines 70-80) and the imports it leaves unused. `read` (line 14-22) keeps its logic; its `.context(..)` text becomes `knowledge starting commit unavailable: no baseline was recorded when this knowledge session started` (no other file or test pins the old text). `capture`, `write`, `validate_hash` and `path` stay: the daemon records a baseline at every knowledge session launch (`orchestrator/core/session_lifecycle.rs:94`). `daemon::read_user_token` stays; other code uses it.
   In `verify/completion/knowledge.rs` delete the test `a_missing_session_baseline_recovers_only_from_a_trusted_ancestor` (it calls `baseline::recover` five times and exercises only the deleted function). The other tests of that module keep `seeded_repo`, `sync` and `git`; delete a helper or import only if the compiler reports it unused.
2. Flat knowledge layout. Delete `KnowledgeLayout` (`fs/knowledge/types.rs:11-19`), its export and doc mention (`fs/knowledge/mod.rs:10,33`) and `KnowledgeDir::layout` (`dir.rs:127-133`). Rename `refresh_index_if_hierarchical` to `refresh_index`: it always calls `write_index` and keeps its warning text; update `dir.rs:188,234,289` and `commands/knowledge/annotate.rs:56`. `initialize` keeps writing the index for a fresh directory only; reword its doc to say so. In `commands/knowledge/sync.rs` delete `upgrade_flat_layout`, the `upgraded` flag, the `"upgraded"` JSON key and the "Upgraded the knowledge directory" line: `sync` and `bootstrap` call `KnowledgeDir::from_root(root).refresh_index()` and `refresh_index_best_effort` is deleted (it duplicated that method); `catalog_failure_context()` takes no argument and returns "the knowledge index step completed before this failure; rebuilding the derived context catalog failed (cached state under .loom/cache/ that a re-run rebuilds)"; `print_json` and `print_human` lose the parameter. `bootstrap/mod.rs:228-234` follows. Reword the doc comments naming flat or pre-hierarchy directories (`sync.rs:12,38,67,89,117`, `check.rs:99-100`) and the `Sync` doc comment in `cli/types_memory.rs` (the line `/// Rebuild derived context artifacts, and upgrade a flat knowledge dir (creates INDEX.md)`, which is the `loom knowledge --help` text) to `/// Rebuild the index and derived context artifacts`. In the three skill files listed under Files owned, delete the clause that says `sync` performs a flat-to-hierarchical upgrade (`skills/loom-usage/SKILL.md` has two: the sentence beginning "It rebuilds derived retrieval artifacts" and the comment line `# Rebuild derived retrieval artifacts and upgrade a legacy flat tree if needed`, which becomes `# Rebuild derived retrieval artifacts`; `plan-template.md` and `bookend-stages.md` each name "any one-time flat-to-hierarchical upgrade").
3. Tests of the layout. In `fs/knowledge/tests_dir.rs` delete `test_initialize_never_migrates_an_existing_flat_dir`, turn `test_append_target_refreshes_index_only_when_hierarchical` into `test_append_target_refreshes_the_index` (an index-less directory gets one after the append) and drop every `layout()` assertion. In `commands/knowledge/tests_sync.rs` delete `sync_flat_directory_still_upgrades_and_reports_upgraded_true` and `sync_upgrades_a_legacy_directory_end_to_end`, drop the `upgrade_flat_layout` assertions of the already-hierarchical test and rename it `sync_refreshes_the_index`, drop the `make_legacy` import and fix the module doc. In `commands/knowledge/tests.rs` delete `make_legacy` and `test_sync_upgrades_legacy_dir`. `tests_legacy.rs` holds `test_update_tier1_byte_identical_legacy_and_hierarchical` and `test_update_legacy_dir_never_creates_index_or_category_dir` (delete both) and `test_update_topic_target_writes_under_category_dir` (current behaviour): move that test into the new `tests_update_target.rs` with a one-line module doc and the imports it needs, delete `tests_legacy.rs`, and replace the `#[cfg(test)]`, `#[path = "tests_legacy.rs"]` and `mod tests_legacy;` lines in `commands/knowledge/mod.rs` (about lines 183-185) by `#[cfg(test)]` and `mod tests_update_target;` (a sibling file needs no `#[path]`), so the test runs as `commands::knowledge::tests_update_target::test_update_topic_target_writes_under_category_dir`.
4. `loom completions --migrate`. Delete the `migrate` field (`cli/types_runtime.rs:69-71`), the branch at `cli/dispatch.rs:157-159`, and in `completions/install.rs` `check_migration`, `check_rc_files`, `check_stale_files`, `print_current_status` and any helper or constant only they call.
5. `read_auth_token`. Delete it (`daemon/server/tokens.rs:88-95`) and its re-exports (`daemon/server/mod.rs:46`, `daemon/mod.rs:22`); `commands/status/ui/tui/daemon_client.rs` (lines 9 and 54) calls `read_user_token`, the function it forwarded to.
6. `git/worktree/mod.rs:31`: change the comment to "Re-exports of the submodules' public items".

## Traps

- `rg -n 'read_auth_token|make_legacy|tests_legacy|refresh_index_best_effort|refresh_index_if_hierarchical|KnowledgeLayout|upgrade_flat_layout|check_migration|RecoverBaseline|recover_baseline|recover-baseline' loom` must print nothing when you finish.
- `knowledge sync` holds the directory lock inside `write_index`; never call `refresh_index` from code that already holds the knowledge lock (see `doc/loom/knowledge/mistakes/knowledge-cli-invariants.md`).
- `diagnose` in `check.rs` keeps its `INDEX.md exists &&` guard; only its comment changes.
- Deleting a function can leave a private helper or import unused; remove those, since clippy runs with `-D warnings`.
- The migration of permissions (`migrate_legacy_trust`) belongs to another unit; do not touch `fs/permissions/`.

## Done when

All greps in Traps print nothing; `rg -n 'flat-to-hierarchical|legacy flat tree' skills loom/src` prints nothing; `loom knowledge sync --json` output has no `upgraded` key (check `print_json`); `loom knowledge --help` lists no `recover-baseline`.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib fs::knowledge::
cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::sync::tests
cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::tests_update_target
cargo test --manifest-path loom/Cargo.toml --lib daemon::server::
cargo test --manifest-path loom/Cargo.toml --lib verify::completion::
```

Report as edits in files you do not own: `README.md` lines 703 and 1506 still show `loom completions --migrate`; `README.md` lines 386 and 1136 still say `loom knowledge sync` performs the flat-to-hierarchical upgrade.
