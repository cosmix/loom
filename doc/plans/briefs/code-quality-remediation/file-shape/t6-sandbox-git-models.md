# file-shape / T6: sandbox config, worktree git, stage model files

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child (`git::worktree::` tests build repositories: compile them, do not run them).

## Goal

Six production rows leave the ledger: `file src/sandbox/config.rs 708`, `file src/models/stage/types.rs 567`, `file src/models/stage/methods.rs 492`, `function src/models/stage/defaults.rs default 76`, `function src/git/worktree/base.rs resolve_base_branch 90`, `function src/git/worktree/discovery.rs find_worktree_by_prefix 55`. No behaviour, public path or serialized form changes.

## Files owned

`src/sandbox/**`, `src/git/**`, `src/models/**`. Create `src/sandbox/config/tests.rs`, `src/models/stage/status.rs`, `src/models/stage/kinds.rs`, `src/models/stage/lifecycle.rs`. This territory holds no fragment and no `too_many_arguments` allow. `src/git/worktree/settings.rs` has no row (exactly 400 lines): leave it alone.

## Start from

```bash
rg -n '^(file|function) src/(sandbox|git|models)/' maintainability-baseline.txt
rg -n '^pub (enum|struct|const)|^impl|^#\[cfg\(test\)\]' src/models/stage/types.rs
rg -n '^impl|^    (pub(\(\w+\))? )?fn ' src/models/stage/methods.rs
rg -n 'super::types::|stage::types::' src/models src -g '*.rs'
```

The shared-types stage reshaped `Stage` and `StageDefinition` to one field list and may have changed `types.rs`, `methods.rs` and `defaults.rs`; work the files as the commands show them. A row the ledger no longer lists is done.

## Steps

1. `sandbox/config.rs`: move `mod tests { .. }` to `src/sandbox/config/tests.rs` (the directory `config/` exists beside the file) and leave `#[cfg(test)] mod tests;`. The tests use `super::*` and the private `normalize_parent_escape`; both still resolve. The file ends near 271 lines.
2. `models/stage/types.rs`: split at three seams. `status.rs` takes `StageStatus`, `StatusBucket` and their `Display` and `FromStr` impls with all doc comments; `kinds.rs` takes `StageType`, `ExecutionMode`, `PermissionMode` and its impl, `SuccessCriteria`, `WiringTest`, `DeadCodeCheck`, `RegressionTest`, `ALLOWED_REASONING_EFFORTS` and `StageOutput`; `types.rs` keeps `Stage`. Declare `mod kinds; mod status;` in `models/stage/mod.rs` and rewrite its `pub use types::{..}` into `pub use kinds::{..}; pub use status::{StageStatus, StatusBucket}; pub use types::Stage;` with the same names. Repoint every `super::types::X` import under `src/models/stage/` (`issue_history.rs`, `merge_block.rs`, `defaults.rs`, `methods.rs`, `phases.rs`, `sandbox_config.rs`, `transitions.rs`, `verdict_completion.rs`, `dispute_budgets.rs`, `status_display.rs`, `persisted.rs` and any test file the search shows) to `super::{X, ..}`, the names `mod.rs` re-exports, so no importer names `kinds` or `status` directly; `Stage` itself comes from `super::Stage`. `crate::models::stage::X` paths elsewhere in the crate stay.
3. `models/stage/methods.rs`: move the status-transition methods of `impl Stage` into `lifecycle.rs`: from `try_transition` through `try_request_adjudication`, including `force_status_with_reason`, `stamp_completed` (keeps `pub(super)`; `merge_block.rs` and `verdict_completion.rs` call it) and every `try_*`. Declare `mod lifecycle;` in `mod.rs`. `methods.rs` keeps constructors, `from_definition`, the `effective_*` accessors, collection mutators, fix attempts, hold and release, outputs and attempt timing, and its three `#[cfg(test)]` module declarations. The tests live in `methods_tests.rs` and `methods_*_tests.rs` and stay.
4. `models/stage/defaults.rs`: `impl Default for Stage` is one exhaustive literal with no seam to extract (76 lines, about 75 fields). Keep it exhaustive: it names every field of `Stage` exactly once, with no `..Default::default()` and no base expression, so a new field stays a compile error; a reviewer reads the regrouped literal field by field against the `Stage` declaration. Keep `#[rustfmt::skip]`, keep the fields in declaration order, and pack the fields of each group of the declaration (identity, status and dependencies, timestamps, retry and failure, merge, goal checks, review and fix attempts, model and lanes, plan fields) onto as few lines as fit in 100 columns, each group under a one-word comment, until `fn default` is 46 lines or fewer; merge two groups under one comment when the count still stands above 46. Keep every value, including the two separate `Utc::now()` calls. After the shared-types stage the field list may differ from the one above: work the literal you find.
5. `git/worktree/base.rs`: split `resolve_base_branch` into `unmerged_dependencies<'a>(dependencies: &'a [String], graph: &ExecutionGraph) -> Result<Vec<(&'a str, bool, bool)>, BaseBranchError>` (the loop over dependencies, keeping the `Dependency '{dep}' not found in graph` error and the debug log), `single_dependency_base(dep: &str, completed: bool, merged: bool, target: String, graph: &ExecutionGraph, repo_root: &Path) -> Result<ResolvedBase, BaseBranchError>` (the single-dependency branch: use its branch, fall back to the target with the warning, or the scheduling error) and `not_ready_error(stage_id, unmerged) -> BaseBranchError` (the multi-dependency message). Messages unchanged.
6. `git/worktree/discovery.rs`: extract `prefix_matches(worktrees_dir: &Path, id: &str) -> Result<Vec<PathBuf>>` (the directory scan with its context message); `find_worktree_by_prefix` keeps the exists check, the exact-match shortcut and the 0, 1, many match arms with the ambiguity message.
7. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- `StageStatus` serializes without a rename attribute and `StageType` with `kebab-case`; move the derive and serde attributes with each type.
- `Stage` has `#[serde(..)]` attributes on fields; leave the struct text as it is.
- `status_display.rs` and `transitions.rs` also `impl StageStatus`; the three impl blocks stay in their files.
- `models/stage/mod.rs` holds `DEFAULT_HUNG_TIMEOUT_SECS`, which `methods.rs` imports through `super::`; keep it there.
- `build_cache.rs` cites the test path `sandbox::config::tests::..` in a comment; the module path is unchanged.
- In `base.rs`, `resolve_target_branch` runs once per call before the dependency checks; keep the call order.

## Done when

`src/sandbox/config.rs`, `types.rs` and `methods.rs` are at or under 360 lines each; `default` is 46 lines or fewer; `cargo test --test maintainability` lists the six rows as stale and shows no `new violation` in your files.

## Proof

```bash
cargo check --all-targets
cargo test --lib models::stage::
cargo test --lib sandbox::
cargo test --test maintainability
```
