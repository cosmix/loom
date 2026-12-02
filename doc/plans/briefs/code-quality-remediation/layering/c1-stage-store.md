# layering / C1: stage persistence to fs::stage_store and stage_state, levels to models

Tier: codex gpt-6.2-sol, effort high. Wave 1, alone. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory; run cargo there. No git, no `.loom/`, no test that needs a git fixture. Use plain `mv`, never `git mv`.

## Goal

`verify::transitions` ceases to exist. Its persistence half becomes `crate::fs::stage_store`, its state-machine half becomes `crate::stage_state`, and `compute_all_levels` becomes `crate::models::levels::compute_all_levels`. After this unit nothing under `src/fs`, `src/models` or `src/git` reaches `verify` through stage persistence, and `verify` keeps no alias. Every importer in the tree is repointed: the files `rg -l 'verify::transitions' src tests` lists (several hundred, under `src` and `tests`) plus those the re-export search in step 7 lists. The removals stage may have deleted some; rerun both searches until they print nothing.

## Files owned

`src/verify/transitions/**` (delete after the moves), `src/fs/stage_store/**` and `src/stage_state/**` (create), `src/models/levels.rs` (create), `src/plan/graph/**`, `src/verify/mod.rs`, `src/lib.rs`. You also edit the mod declarations the moves require in parent module files (`src/fs/mod.rs` and `src/models/mod.rs`, one line each) and the import lines of the moved items in every file of the tree, and those lines only. The one other kind of edit is comment text that names a moved path (step 8).

## Read only

`tests/layering_contracts.rs` (frozen, written by the contract session; may not exist yet). Never edit it.

## Start from

`src/verify/transitions/{mod,persistence,serialization,state,dependency_cache}.rs`, `src/verify/transitions/tests/`, `src/plan/graph/levels.rs`, `src/verify/mod.rs` (the `pub mod transitions;` line and the `pub use transitions::{...}` block). Anchor by symbol: the removals stage already edited `persistence.rs`.

## Steps

1. Moves (`mv`): `persistence.rs`, `serialization.rs` to `src/fs/stage_store/`; `tests/{persistence,serialization,update_stage,phase_close}.rs` to `src/fs/stage_store/tests/`; `state.rs`, `dependency_cache.rs` to `src/stage_state/`; `tests/{dependency_block_reasons,dependency_satisfaction,dependency_satisfaction_real_git,dependency_triggers,state_transitions}.rs` to `src/stage_state/tests/`; `src/plan/graph/levels.rs` to `src/models/levels.rs` (its inline tests move with it). Then delete `src/verify/transitions/` (the old `mod.rs` and `tests/mod.rs` are replaced by steps 2 and 3).
2. `src/fs/stage_store/mod.rs`: the old `transitions/mod.rs` doc, `mod persistence; mod serialization;`, `#[cfg(test)] pub(crate) mod tests;`, and the same `pub(crate) use persistence::update_stage_at_path;`, `pub use persistence::{create_stage, list_all_stages, load_stage, save_stage, update_stage};`, `pub use serialization::{parse_stage_from_markdown, serialize_stage_to_markdown};`.
3. `src/stage_state/mod.rs`: `mod state; #[cfg(test)] mod tests;` and `pub use state::{are_all_dependencies_satisfied, are_all_dependencies_satisfied_cached, describe_dependency_block, transition_stage, trigger_dependents, DependencyBlock};`. `state.rs` keeps declaring `dependency_cache` through its `#[path = "dependency_cache.rs"]` line.
4. Tests: `src/fs/stage_store/tests/mod.rs` holds the old `create_test_stage` helper, made `pub(crate)`, plus `mod persistence; mod serialization;`. `src/stage_state/tests/mod.rs` declares the five moved files; they take the helper from `crate::fs::stage_store::tests::create_test_stage` (replace `use super::create_test_stage;`). `persistence.rs` keeps its two `#[path = "tests/update_stage.rs"]` and `tests/phase_close.rs` attributes unchanged.
5. Internal imports: `persistence.rs` `use crate::plan::graph::levels::compute_all_levels;` becomes `crate::models::levels::compute_all_levels`; `state.rs` `use super::persistence::{list_all_stages, load_stage, update_stage};` becomes `use crate::fs::stage_store::{list_all_stages, load_stage, update_stage};`. Nothing under `fs/stage_store` may mention `stage_state` or `verify`.
6. Declarations: `pub mod stage_state;` in `src/lib.rs` (after `stage_service`), `pub mod stage_store;` in `src/fs/mod.rs` (after `stage_request`), `pub mod levels;` in `src/models/mod.rs`. In `src/plan/graph/mod.rs` delete `pub mod levels;`, add `use crate::models::levels::compute_all_levels;` and call it directly in `ready_stages`. In `src/verify/mod.rs` delete `pub mod transitions;` and the whole `pub use transitions::{...}` block; no line of that file may contain the word `transitions`.
7. Rewrite every importer. Name classes: STORE = `load_stage save_stage create_stage update_stage update_stage_at_path list_all_stages parse_stage_from_markdown serialize_stage_to_markdown` go to `fs::stage_store`; STATE = `transition_stage trigger_dependents are_all_dependencies_satisfied are_all_dependencies_satisfied_cached describe_dependency_block DependencyBlock` go to `stage_state`.
   - Do the rewrite with one script, never file by file. The files are several hundred and a hand edit of each does not fit the unit's time limit. Write the script outside the tree (perl or python), feed it the list `rg -l 'verify::(transitions|load_stage|save_stage|list_all_stages|serialize_stage_to_markdown|transition_stage|trigger_dependents)' src tests`, and have it apply these rules to the whole text of each file (multi-line aware):
     - `(crate|loom)::verify::transitions::NAME` and `(crate|loom)::verify::NAME` with NAME a STORE name become `$1::fs::stage_store::NAME`; with NAME a STATE name they become `$1::stage_state::NAME`. A word boundary follows NAME.
     - `use (crate|loom)::verify::transitions::{ ... };` (single or multi-line, also inside functions and `mod tests`) whose names are all STORE becomes `use $1::fs::stage_store::{ ... };`; all STATE becomes `use $1::stage_state::{ ... };`. A group holding both classes is left unchanged and the script prints its file name. The same applies to the group form of the re-exports, `use (crate|loom)::verify::{load_stage, ...};`.
     - Save the script's output list: the printed mixed groups are the only files to edit by hand.
   - Mixed groups (hand edit, split into one `use` line per class). Find the files with `rg -l 'verify::transitions' src tests | xargs rg -l -w 'transition_stage|trigger_dependents|are_all_dependencies_satisfied|are_all_dependencies_satisfied_cached|describe_dependency_block|DependencyBlock'`; they include `src/commands/stage/{complete_force,knowledge_complete,merge/landing,progressive_complete/finish}.rs`, `src/orchestrator/core/{recovery_guards,stage_launch_policy}.rs`, the five moved `stage_state/tests` files, `tests/{completion_flow,failure_resume,stage_transitions}.rs`, `tests/e2e/{sequential,parallel}.rs` and `tests/e2e/helpers/utils.rs`.
   - Then run `cargo check --all-targets` once and fix the remainder by hand: `use` groups or qualified paths the rules did not match (for example `loom::verify::{load_stage, save_stage}` in `tests/refusal_adjudication_contracts.rs`), and the two callers that name the item by full path, below.
   - `src/fs/stage_request/apply.rs` and `src/git/merge/mod.rs` call `load_stage` by full path: they become `crate::fs::stage_store::load_stage`.
   - `use crate::plan::graph::levels;` (9 files under `src/commands/status/`), `use crate::plan::graph::levels::compute_all_levels;` (`commands/plan/verify/checks.rs`, `commands/init/plan_setup.rs`), `crate::plan::graph::levels::compute_all_levels(` (`orchestrator/core/lifecycle_snapshot.rs`) become `crate::models::levels`. In `src/commands/graph/levels.rs` replace `pub use crate::plan::graph::levels::compute_all_levels;` by a private `use crate::models::levels::compute_all_levels;` (nothing imports the re-export).
8. Comment text naming the old path: `src/models/stage/phases.rs` (line 3), `src/orchestrator/signals/retrieval.rs` (109), `src/verify/contracts/store.rs` (22), `src/orchestrator/core/recovery_guard_tests.rs` (119). Write the new path.

## Traps

- A group such as `{load_stage, trigger_dependents}` that is rewritten whole to one module compiles for neither half. Split by class.
- `src/verify/mod.rs` must keep no `pub use` of the moved names, and no line of it may contain `transitions`, `stage_store`, `stage_state`, `load_stage`, `save_stage` or `list_all_stages`; the contracts `stage-persistence-lives-in-fs` and `moved-items-have-one-home` reject a second import path. A `pub use` left behind to save a compile error makes two paths for one item. `fs/stage_store/mod.rs` and `stage_state/mod.rs` re-export from their own submodules (`persistence`, `serialization`, `state`): that is the item's one home and stays.
- The integration files under `tests/` (`rg -l 'verify::transitions' tests`) build only in `cargo build --all-targets`; a plain `cargo build` does not check them.
- Keep every signature as it is today, including `update_stage<F>(stage_id: &str, work_dir: &Path, modify: F) -> Result<Stage>` and `pub(crate) update_stage_at_path`.
- `src/stage_state/tests/dependency_satisfaction_real_git.rs` needs a real git repository: compile it, do not run it.
- A file edited by `removals` may differ from what you remember (migration code gone); copy what is on disk.
- `src/models/mod.rs` and `src/fs/mod.rs` get one line each; do not reorder or touch their other lines.
- The size ledger has no row for any file you move (checked with `rg -n '<path>' maintainability-baseline.txt` for each moved path). Rows exist for `tests/completion_flow.rs`, `tests/stage_transitions.rs`, `tests/e2e/sequential.rs`, `tests/e2e/parallel.rs` and `src/commands/init/plan_setup.rs`, files whose import lines you rewrite in place: a rewrite that turns one `use` line into two moves no function line, but never add a line inside a function body there.

## Done when

`rg -n 'verify::transitions|verify::(load_stage|save_stage|list_all_stages|serialize_stage_to_markdown)' src tests` has no hit; `src/verify/transitions` is absent; `rg -n 'crate::verify' src/fs/stage_store src/fs/stage_request/apply.rs src/git/merge/mod.rs` finds nothing. `rg -n -i 'transitions|stage_store|stage_state|load_stage|save_stage|list_all_stages' src/verify/mod.rs` has no hit. Contracts `stage-persistence-lives-in-fs` and the `fs`, `git` halves of `models-fs-git-do-not-import-verify` are satisfied.

## Proof

```bash
cargo build --all-targets
cargo test --lib fs::stage_store::
cargo test --lib models::levels::
cargo test --lib stage_state:: -- --skip dependency_satisfaction_real_git
```
