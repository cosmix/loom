# file-shape / T7: init, clean, repair, resume, sessions, graph and knowledge commands

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md` (the rules for the three jobs). Both come before this file.

## Goal

Every production row of the size ledger under your files is gone, and `clippy::too_many_arguments` no longer appears in them. Each function row is retired by extracting named helpers, each oversized file by moving its inline tests out. Output, messages and file contents stay byte for byte as they are.

## Files owned

`src/commands/init/**`, `src/commands/clean/**`, `src/commands/repair.rs`, `src/commands/repair/**`, `src/commands/resume.rs`, `src/commands/resume/**`, `src/commands/sessions.rs`, `src/commands/graph/**`, `src/commands/knowledge/**`. Create `src/commands/clean/tests.rs`, `src/commands/clean/worktrees/tests.rs`, `src/commands/init/plan_setup/tests.rs`. You edit no file outside these globs.

`src/commands/clean/sessions.rs` is in your territory, and T4b edits two spots in it: the `create_wrapper_script` call in `write_session_tombstones` becomes a `WrapperSpec` literal and the file gains the `use` for `WrapperSpec`. Leave those lines alone; make any other edit there as usual.

## Read only

`tests/file_shape_contracts.rs` (frozen). `src/cli/types_memory.rs` (`KnowledgeContextArgs`). `src/cli/dispatch.rs` and `src/cli/mod.rs` belong to T9; do not edit them.

Pinned with T9: `crate::cli::KnowledgeContextArgs` is exported from `src/cli/mod.rs` as `pub(crate) use types_memory::{AnnotateArgs, BootstrapArgs, KnowledgeContextArgs};` (T9 adds the name), its fields are public: `stage: Option<String>`, `query: String`, `budget_tokens: usize`, `scope: String`, `require_id: Vec<String>`, `history: bool`, `require_compact: bool`, `explain: bool`, `json: bool`. The callee is `pub fn context(args: KnowledgeContextArgs) -> Result<()>`; T9 changes its one caller in `src/cli/dispatch.rs`.

## Re-derive before starting

Earlier stages changed the tree (`.work` layout code was removed, `compute_all_levels` has a new home); sizes below are from before them. Run, from `loom/`:

```bash
rg -n '^(file|function) src/commands/(init|clean|repair|resume|sessions|graph|knowledge)' maintainability-baseline.txt
rg -n 'too_many_arguments' src/commands
wc -l src/commands/clean/mod.rs src/commands/clean/worktrees.rs src/commands/init/plan_setup.rs src/commands/repair.rs src/commands/resume.rs src/commands/sessions.rs src/commands/graph/tree.rs src/commands/knowledge/context.rs
```

Ignore rows whose path is a test path (`tests.rs`, `tests_*`, `*_tests`, a `tests` directory). Measure with `cargo test --test maintainability 2>&1 | rg 'commands/(init|clean|repair|resume|sessions|graph|knowledge)'`. "no longer violates its limit; remove it" means done. "shrank from X to N lines" with N above 400 (file) or 50 (function) means not done. "add `...`" means you created a new violation.

## Steps

1. `src/commands/clean/mod.rs` (386 lines): move the inline `mod tests { ... }` body unchanged into `src/commands/clean/tests.rs` and declare `#[cfg(test)] mod tests;`. `print_summary` (52): extract `counted(count: usize, noun: &str, plural_suffix: &str) -> String` (`"{count} {noun}{suffix}"`, suffix empty at 1) and `removed_items(stats: &CleanStats) -> Vec<String>` holding the four `items.push` blocks (worktree/s, branch/es, session/s, `state directory`).
2. `src/commands/clean/worktrees.rs` (386): move the inline tests to `src/commands/clean/worktrees/tests.rs` the same way. `clean_worktrees` (103): extract `prune_stale_worktrees(repo_root)`, `remove_stage_worktrees(repo_root, &stage_ids) -> (usize, usize)` (the `cleanup_multiple_stages` call and its per-stage printing) and `remove_worktrees_dir(&Path) -> Result<()>`. The base-branch cleanup block between the stage removal and `remove_stage_caches` was deleted by the removals stage; if one still stands, report it. Keep the order: prune, missing-directory check, stage ids, stage removal, `remove_stage_caches`, directory removal.
3. `src/commands/init/plan_setup.rs`: move the `#[cfg(all(test, unix))] mod tests` body to `src/commands/init/plan_setup/tests.rs`, keeping that attribute on `mod tests;`. `initialize_with_plan` (175): extract `print_plan_notices(parsed_plan, repo_root)` (the `Plan parsed` line, tmux advisory, knowledge and sandbox warnings), `suggest_network_domains(parsed_plan, repo_root)`, `write_plan_table(work_dir, parsed_plan, canonical_path, repo_root, base_branch)` (relative source path, header comment, `plan_table`, `write_config`), `persist_run_records(work_dir, parsed_plan)` (`remove_current`, plan snapshots, remote-control default), `persist_context_ceilings(work_dir, parsed_plan)` and `write_stage_files(work_dir, parsed_plan, &stages) -> Result<usize>` (the stages directory, heading and per-stage loop). The structural preflight warnings stay inline between the domain suggestion and the config write. Console order is observable and must not change.
4. `src/commands/graph/tree.rs` `build_tree_display` (57): extract `sorted_by_level(stages, &levels) -> Vec<&Stage>` and `level_counts(&sorted, &levels) -> HashMap<usize, usize>`.
5. `src/commands/repair.rs` `execute` (84): extract `print_mode_banner(fix: bool)`, `print_issues(issues: &[DetectedIssue])` (the icon, severity and fix lines) and `print_critical_hint(issues: &[DetectedIssue])`.
6. `src/commands/resume.rs` `execute` (57): extract `print_handoff_summary(handoff_path: Option<&Path>) -> Result<()>` (first 20 lines or "No handoff found") and `confirm_resume() -> Result<bool>` (prompt and `y` check).
7. `src/commands/sessions.rs` `kill` (54): extract `ids_to_kill(work_dir, session_ids, stage) -> Result<Option<Vec<String>>>`; `None` means "No sessions found for stage" was printed and `kill` returns `Ok(())`.
8. `src/commands/knowledge/context.rs`: `context` has nine parameters. Change it to `pub fn context(args: KnowledgeContextArgs) -> Result<()>` with `use crate::cli::KnowledgeContextArgs;`. First line of the body: `let KnowledgeContextArgs { stage, query, budget_tokens, scope, require_id, history, require_compact, explain, json } = args;` (rustfmt lays it out), so the rest of the body reads the same names as today. Delete the `#[allow]` and the three-line comment above it that argues against a struct.

## Traps

- A moved test keeps its name, attributes and `use` lines; the module stays named `tests`, so `commands::clean::tests::` filters keep matching.
- Split by `<name>.rs` plus `<name>/` (never `<name>/mod.rs` for an existing top-level file). `clean/mod.rs` is already a directory module, so `mod tests;` resolves to `clean/tests.rs`.
- `build_stage_query` in `knowledge/context.rs` keeps its six parameters; `tests_context.rs` calls it.
- If `cargo check` reports `crate::cli::KnowledgeContextArgs` missing, or reports a mismatch at its one caller in `src/cli/dispatch.rs`, T9's edits are not merged yet; every other error is yours.
- Knowledge mistake "Moving helpers changed module visibility": after each move check the whole `pub(super)` and `pub(crate)` chain and run `cargo build --all-targets`, which builds the test targets.
- `src/commands/clean/worktrees.rs` and `run_bare_clean` print near-identical prune results with different words; keep both texts.
- Ledger: no row of `maintainability-baseline.txt` names a function that moves in this unit besides the rows this brief retires (checked for `src/commands/clean/mod.rs`, `worktrees.rs` and `plan_setup.rs`). Re-run `rg -n '<path>' maintainability-baseline.txt` for each file you move or rename; a function with a row keeps under 50 lines at its new path.

## Done when

No production row of the ledger names a file above; `rg too_many_arguments src/commands/knowledge` is empty; `cargo build --all-targets` passes with no unused import. Contracts `production-ledger-rows-are-retired` and `no-too-many-arguments-allow` can pass for these paths.

## Proof

```bash
cd loom
cargo build --all-targets
cargo test --lib -- commands::graph:: commands::resume:: commands::sessions:: commands::init:: commands::knowledge::
cargo test --test maintainability 2>&1 | rg 'commands/'
```

Tests under `commands::clean::` and `commands::repair::` build git fixtures: compile them and say in the report that they were not run.
