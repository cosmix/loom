Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# Stage units-verify, worker w2-delete-table (lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you; why: threads one plan-level list through validate_structural_preflight and rewrites plan 1 shape code whose names are read at the stage base)

Builds decisions V3 (the worker table has no reader) and V4 (regenerated paths force no edge) of common.md. Worker w1-units-rules runs beside you in the same stage and owns the v2_units files; worker w3-tier-tests runs after you and owns the two contract test files named below. Estimate: 30 minutes.

## Files you own

Production:
- `loom/src/plan/schema/structural_checks.rs` (edit)
- `loom/src/plan/schema/structural_checks/glob_scope.rs` (the foundation created it and moved `glob_prefixes_overlap` into it from `structural_checks.rs` as `pub(crate)`, for w1's ownership rule: keep that function as it is and add `matches_declared_files` and `normalize_path` beside it; the foundation also made `transitive_dependencies` in `structural_checks.rs` `pub(crate)`: keep it so)
- `loom/src/plan/schema/structural_checks/worker_table.rs` (delete)
- `loom/src/plan/schema/structural_checks/worker_table/` (delete the directory: plan 1's `tier.rs`, `tier_tests.rs` and any `mod` file)
- `loom/src/plan/schema/structural_checks/shape.rs` (plan 1 file; edit)
- `loom/src/plan/schema/validation.rs` (edit)
- `loom/src/plan/schema/mod.rs` (one line: delete plan 1's re-export `pub use structural_checks::worker_table::worker_tier_counts`)
- `loom/src/plan_check/checks.rs` (`soft_checks` and `shape_of`; this stage owns no other line of the file)
- `loom/src/commands/init/plan_setup.rs` (one call in `initialize_with_plan`; the file belongs to a merged earlier stage of this plan and you may edit that one call)
- `loom/src/commands/plan/verify/shape_print.rs` (plan 1 file; edit)

Tests:
- `loom/src/plan/schema/structural_checks/worker_table_tests.rs` (delete)
- `loom/src/plan/schema/structural_checks/shape_tests.rs` (plan 1 file; rewrite two tests, add two)
- the in-file `mod tests` of `loom/src/plan/schema/structural_checks.rs` (add one test, fix five call sites)
- the unit tests of `shape_print.rs` (plan 1; find them with `rg -n 'workers_are_absent' loom/src/commands/plan/verify`)

Read only: `loom/src/fs/lexical.rs` (`normalize_lexically`), plan 2's file `loom/src/plan/regenerated.rs` (`is_regenerated`, built by stage compiled-skeleton), `loom/src/models/stage/units.rs` (`UnitSpec`, `Lane`), `loom/src/plan/schema/validation/v2_units.rs` (w1's; it imports `matches_declared_files` and `normalize_path` from your `glob_scope.rs`).

Not yours: `loom/tests/plan_shape_contracts.rs` and `loom/tests/integration/plan_verify.rs` (w3); `v2_units*.rs`, `v2_fields.rs` (w1). The foundation placed `warnings.extend(...lane_fact_warnings(stages))` in `validate_structural_preflight`: keep that line when you move the body.

## Code map (read at d1f0d20c6; line numbers are hints)

`loom/src/plan/schema/structural_checks/worker_table.rs` (248 lines):
- `mod tier;` and `pub use tier::{check_worker_tiers, worker_tier_counts};`; `WorkerClaim`, `WorkerRow`, `worker_claims`, `worker_rows`, `named_column`, `markdown_row`, `is_divider_row`, `table_rows`, `claim_path`, `cell_path`, `strip_trailing_annotation`, `non_empty`, `duplicate_claim_warnings`, `outside_files_warnings`: the table parser and its two warnings.
- `check_worker_table_ownership(stages)` (~l.38): called by `check_file_ownership`.
- `matches_declared_files(path, declared_files)` (~l.240, private): true when the path equals a normalised declared pattern or a declared glob matches it.
- `normalize_path(cell)` (~l.170, private): `normalize_lexically(Path::new(cell_path(cell))).and_then(non_empty)`.

`loom/src/plan/schema/structural_checks.rs` (312 lines):
- `pub(super) mod worker_table;` and `#[cfg(test)] mod worker_table_tests;` at the top, beside `dependency_why`, `shape` and their tests.
- `check_overlapping_files_without_dependency(stages)` (~l.108): closure matrix over `dependencies`, then a pair loop over `stages[i].files` x `stages[j].files` calling `glob_prefixes_overlap`.
- `check_file_ownership(stages)` (~l.157): overlap check, then `worker_table::check_worker_table_ownership(stages)`, `check_missing_summaries` and `dependency_why::check_dependency_reasons`.
- `transitive_dependencies` is `pub(super)`; `glob_prefixes_overlap` is private.
- `mod tests` with a `stage(id, deps, files, description)` helper and five tests that call `check_overlapping_files_without_dependency(&stages)`.

`loom/src/plan/schema/validation.rs` (116 lines): `validate_structural_preflight(stages, repo_root)` (~l.90) builds warnings: stage warnings, `check_cross_stage_wiring_coverage`, `check_file_ownership(stages)`, `check_worker_tiers(stages)`, `check_declared_skills`, `warn_repo_paths`. Its doc comment has the bullet "Worker rows above the floor lanes whose Tier cell gives no reason, and declared" / "skills the skill index cannot load" (two lines).

`loom/src/plan_check/checks.rs`: `soft_checks(metadata, repo_root, hard_errors, notes)` calls `validate_structural_preflight(stages, repo_root)` (~l.36).

`loom/src/commands/init/plan_setup.rs`: `initialize_with_plan` (~l.138) calls `validate_structural_preflight(&stages, Some(repo_root))`.

Names plan 1 (stage plan-shape) built:
- `structural_checks/worker_table/tier.rs` (132 lines, tests in `tier_tests.rs` beside it, no `mod.rs`): `check_worker_tiers(stages: &[StageDefinition]) -> Vec<String>` and `worker_tier_counts(stages: &[StageDefinition]) -> (usize, usize)`.
- `validation.rs`: `check_worker_tiers(stages)` in `validate_structural_preflight`.
- `plan_check/checks.rs::shape_of`: calls `worker_tier_counts` and passes the result to `plan_shape`.
- `plan/schema/mod.rs`: `pub use structural_checks::worker_table::worker_tier_counts`.
- `structural_checks/shape.rs` (172 lines): `TierCounts { floor, above }`, `plan_shape(stages, default_parallel, workers: TierCounts)`, the shared-file list built by the private `shared_files(own: &[String], other: &[String])` (`counted_files` returns `Vec<&String>`, so its parameters change with it).
- `commands/plan/verify/shape_print.rs`: prints the last line `Workers: {floor} on a floor lane, {above} above it` when `workers.floor + workers.above > 0`; its tests are in `shape_print_tests.rs`.

Read this map again against the stage base before your first edit. Anchor every edit by symbol or sentinel phrase, never by line number. Report any name that moved or is absent. Run `loom map --find-all <symbol>` for `RegeneratedPath` and `is_regenerated` before you start.

## Pinned signatures

```rust
// structural_checks/glob_scope.rs
pub(crate) fn matches_declared_files(path: &str, declared_files: &[String]) -> bool;
pub(crate) fn normalize_path(cell: &str) -> Option<String>;
pub(crate) fn counted_files<'a>(stage: &'a StageDefinition, regenerated: &[RegeneratedPath]) -> Vec<&'a String>;
// validation.rs
pub fn validate_structural_preflight(stages: &[StageDefinition], repo_root: Option<&Path>) -> Vec<String>; // unchanged
pub fn validate_structural_preflight_with(stages: &[StageDefinition], repo_root: Option<&Path>, regenerated: &[RegeneratedPath]) -> Vec<String>;
// structural_checks.rs
pub(super) fn check_overlapping_files_without_dependency(stages: &[StageDefinition], regenerated: &[RegeneratedPath]) -> Vec<String>;
pub(super) fn check_file_ownership(stages: &[StageDefinition], regenerated: &[RegeneratedPath]) -> Vec<String>;
// shape.rs
pub(crate) fn plan_shape(/* plan 1 arguments, minus workers */, regenerated: &[RegeneratedPath]) -> PlanShape;
fn unit_lane_counts(stages: &[StageDefinition]) -> TierCounts;
```

`RegeneratedPath` and `is_regenerated(entry: &str, regenerated: &[RegeneratedPath]) -> bool` come from plan 2's file `loom/src/plan/regenerated.rs` (stage compiled-skeleton). `is_regenerated` matches an entry text against the glob list of the plan.

## Steps

1. **glob_scope.rs.** This stage's main agent declared `mod glob_scope;` in `structural_checks.rs` in its foundation step and moved `glob_prefixes_overlap` into the file. Make the declaration `pub(super) mod glob_scope;` if it is narrower, so `validation/v2_units.rs` (a descendant of `plan::schema`) reaches it. Put into the file:
   - `matches_declared_files`, body unchanged from `worker_table.rs`, now `pub(crate)`.
   - `normalize_path`, now `pub(crate)`, body `normalize_lexically(Path::new(cell.trim().trim_matches('`'))).and_then(|path| { let text = path.to_string_lossy().into_owned(); (!text.is_empty()).then_some(text) })`. This keeps the lexical part and drops the table cell annotation handling (`cell_path`, `strip_trailing_annotation`), which dies with the table. Import `crate::fs::lexical::normalize_lexically`.
   - `counted_files`: `stage.files.iter().filter(|entry| !is_regenerated(&from_root(&stage.working_dir, entry), regenerated)).collect()` (`crate::plan::regenerated::from_root`: a `files:` entry is relative to the stage's `working_dir`, a regenerated glob to the repository root).
   - A `//!` line saying the module holds the file-glob helpers shared by the overlap check, the shape and the unit rules.
   Remove stubs holding the text `replaced by stage units-verify` that the foundation left in this file.
2. **Delete the table.** Delete `worker_table.rs`, `worker_table_tests.rs` and the `worker_table/` directory (plan 1: `tier.rs`, `tier_tests.rs`, any `mod.rs`). In `structural_checks.rs` delete `pub(super) mod worker_table;` and `#[cfg(test)] mod worker_table_tests;`, and the line `warnings.extend(worker_table::check_worker_table_ownership(stages));` in `check_file_ownership`. Rewrite the doc comment of `check_file_ownership` to: "Collect file-ownership warnings that are safe to report before workers run. Stage-level glob overlap is the source of DAG concurrency warnings, and the reason each deep dependency edge states is checked." In `validation.rs` delete the `use ...worker_table::check_worker_granularity;` `check_worker_tiers` (the line there is `use super::structural_checks::worker_table::check_worker_tiers;`), the `check_worker_tiers(stages)` call, and any comment or string literal in `loom/src` that names a deleted symbol. Replace the doc bullet "Worker rows above the floor lanes whose Tier cell gives no reason, and declared skills the skill index cannot load" with "Declared skills the skill index cannot load". In `plan/schema/mod.rs` delete the line `pub use structural_checks::worker_table::worker_tier_counts` (the surrounding `pub use` block stays; delete the whole statement when it holds only that name).
3. **Thread `regenerated`.**
   - `structural_checks.rs`: give `check_overlapping_files_without_dependency` and `check_file_ownership` the `regenerated: &[RegeneratedPath]` parameter. In the pair loop replace `for p1 in &stages[i].files` and `for p2 in &stages[j].files` by `for p1 in counted_files(&stages[i], regenerated)` and `for p2 in counted_files(&stages[j], regenerated)` (import `glob_scope::counted_files`; `glob_prefixes_overlap` takes `&str`: pass `p1`, `p2` as `&String` derefs). The skip is per entry: a stage keeps every entry that is not regenerated. `check_file_ownership` passes the list to the overlap check.
   - `validation.rs`: rename the body of `validate_structural_preflight` to `pub fn validate_structural_preflight_with(stages, repo_root, regenerated)`, pass `regenerated` to `check_file_ownership`, and make `validate_structural_preflight(stages, repo_root)` a one-line wrapper `validate_structural_preflight_with(stages, repo_root, &[])`. Keep the doc comment on the wrapper and say on the new function that `regenerated` is the plan's `loom.regenerated` list. Export `validate_structural_preflight_with` next to `validate_structural_preflight` in `plan/schema/mod.rs`. About 40 test call sites call the old name: leave them unchanged.
   - `plan_check/checks.rs::soft_checks`: call `validate_structural_preflight_with(stages, repo_root, &metadata.loom.regenerated)` (import it from `crate::plan::schema`; keep `validate_structural_preflight` out of the import if nothing else there uses it). Condition: the field holding the list is named differently at the base: use that field, found with `loom map --find-all RegeneratedPath`.
   - `commands/init/plan_setup.rs::initialize_with_plan`: call `validate_structural_preflight_with(&stages, Some(repo_root), ..)`. `parsed_plan` is `&plan.parsed_plan` and has no `regenerated` field of its own: pass `&parsed_plan.metadata.loom.regenerated`.
   - Callers inside `structural_checks.rs` tests: the five calls of `check_overlapping_files_without_dependency(&stages)` become `(..., &[])`. Fix every direct test call of `check_file_ownership` the same way (`rg -n 'check_file_ownership|check_overlapping_files_without_dependency' loom/src loom/tests`).
4. **Shape.** Condition: plan 1's `shape.rs` holds `plan_shape(stages, default_parallel, workers)` with `workers: TierCounts`, and `plan_check/checks.rs::shape_of` computes `worker_tier_counts(stages)` and passes it. Then:
   - add `fn unit_lane_counts(stages: &[StageDefinition]) -> TierCounts` to `shape.rs`: over every stage of the plan, each unit counts once: `floor` = units whose `lane.is_floor()`, `above` = the others. Keep the field `PlanShape.workers` and the type `TierCounts` (fields `floor`, `above`).
   - drop the `workers` parameter from `plan_shape`; it sets `workers: unit_lane_counts(stages)` itself, and gains `regenerated: &[RegeneratedPath]`.
   - the shared-file list of the shape (the comparison of `files:` entries between stages) iterates `counted_files(stage, regenerated)` instead of `stage.files`, with the same `glob_prefixes_overlap` or equality test the base uses. Two stages that share only a regenerated entry list nothing; the other entries still list.
   - `shape_of` in `checks.rs`: delete the `worker_tier_counts` line, pass `&metadata.loom.regenerated` as the new last argument. This one edit and the `soft_checks` call of step 3 are your only edits in that file.
   - Condition: the base `plan_shape` already computes its counts inside or takes a different shape of arguments: keep its argument list, add only `regenerated`, and report the difference.
5. **shape_print.rs.** The printed last line keeps the base wording `Workers: {floor} on a floor lane, {above} above it`. The condition is already `workers.floor + workers.above > 0` and it reads `shape.workers`, so the production file needs no change of behaviour (fix a comment that names a table, if any). Rename the test `workers_are_absent_when_no_table_has_a_tier_column` (in `shape_print_tests.rs`) to `workers_are_absent_when_no_unit_exists` and build its input with a plan whose stages carry no unit.
6. **Verify nothing reads the table.** Run `rg -n 'worker_claims|check_worker_table_ownership|check_worker_tiers|worker_tier_counts|WorkerRow|worker_rows|check_worker_granularity|worker_table' loom/src`. It prints nothing. Anything else it prints is a reader or a comment: fix it, or report it when the file is not yours.

## Tests

- `shape_tests.rs` (plan 1): rewrite `default_parallel_and_workers_pass_through_unchanged`, same name, to build stages with units: it asserts `shape.workers` equals the counts of the units and `default_parallel` is unchanged. It is the one test that passes non-default counts; the other `plan_shape` calls of the file pass `TierCounts::default()` and change only their arguments. Add:
  - `unit_counts_use_is_floor`: stages with units on lanes haiku, codex terra, codex luna, agy helium (floor 4) and sonnet, opus (above 2) across two stages: assert floor 4, above 2. Rejects a count by lane name or by row.
  - `regenerated_shared_file_is_not_listed`: two stages whose `files:` are `web/dist/**` plus `src/a/**` and `web/dist/**` plus `src/b/**` with `web/dist/**` regenerated: the shared-file list is empty; with an empty regenerated list the shape lists `web/dist/**`. A second fixture with Python entries (`app/static/build/**`, `app/store/*.py`) and a third with Rust entries (`target-docs/**`, `loom/src/a.rs`): a stage's other entry that overlaps still lists. A fourth case: two stages with `working_dir` `web` that both list `dist/**` share nothing when `web/dist/**` is regenerated. Rejects a filter by stage, one that ignores the plan list and one that ignores `working_dir`.
- `structural_checks.rs` `mod tests`: add `regenerated_overlap_is_silent_but_a_real_overlap_still_warns`: stages `a` files `web/dist/**`, `web/src/**`; `b` files `web/dist/**`, `web/src/app.ts`; regenerated `web/dist/**`. The warnings hold one message about `web/src/**` and none mentioning `web/dist/**`; with `&[]` both pairs warn. Add a second case with Python entries (`static/**`, `pkg/store/**`) beside the TypeScript one. Rejects a skip per stage.
- Fixtures build `RegeneratedPath` the way plan 2's type defines (read it at the base; construct through its constructor or struct literal, with a test command text the type requires).
- Deleted tests, and why: `worker_table_tests.rs` (all of its tests, 9 at d1f0d20c6, among them `worker_table_indented_without_divider_warns_for_shared_path`, `worker_table_path_outside_declared_files_warns`, `worker_table_distinct_paths_do_not_warn`, `worker_table_repeated_worker_label_is_not_a_conflict`, `worker_table_wildcard_claim_inside_and_outside_declared_files`, `worker_table_claim_climbing_out_of_declared_files_is_outside`, `worker_table_claim_folding_out_of_a_declared_directory_is_outside`, `malformed_or_absent_worker_table_is_silent`, `trailing_new_annotation_is_stripped_from_path`): the parser and both warnings are deleted, no reader remains. Plan 1's `tier_tests.rs` (14 tests): a Tier cell has no reader. The behaviour `matches_declared_files` pins moves to w1's `owns_outside_files_is_an_error`.
- Changed tests, and why: `shape_tests.rs` `default_parallel_and_workers_pass_through_unchanged` (units replace counts passed in) and its other `plan_shape` calls, the `shape_print` test `workers_are_absent_when_no_unit_exists` (renamed), five overlap tests in `structural_checks.rs` (new `&[]` argument). For the integrity paragraph of the stage description, report these lists verbatim as you found them. Contract tests of plan 1 in `loom/tests/plan_shape_contracts.rs` and `test_tier_above_the_floor_needs_a_reason` in `loom/tests/integration/plan_verify.rs` are w3's.
- Search before you finish: `rg -n 'Tier|tier|worker table|Workers:' loom/src/commands/plan loom/src/plan_check loom/src/plan` and list every hit in a file you own that still pins a table or a Tier cell; fix it. Hits in files you do not own go in your report.

## Checks to run

```bash
rustfmt --check --edition 2021 loom/src/plan/schema/structural_checks.rs loom/src/plan/schema/structural_checks/glob_scope.rs loom/src/plan/schema/structural_checks/shape.rs loom/src/plan/schema/validation.rs
cargo build --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::structural_checks::
cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::
rg -n 'worker_claims|check_worker_table_ownership|check_worker_tiers|worker_tier_counts|WorkerRow|worker_rows' loom/src
```

The last command prints nothing and exits 1. Stubs that the foundation left and w1 has not replaced yet may stop `--lib` tests from passing for reasons outside your files: report the failing test names and move on. Run `rustfmt --edition 2021` on the `.rs` files you own, not the project.

## Traps

- `validate_structural_preflight` keeps its two-argument signature: about 40 test call sites use it.
- Soft checks do not run when schema validation fails (`plan_check/report.rs`); unrelated to your edits, do not move a check.
- `glob_prefixes_overlap` treats an empty prefix as overlapping everything (comment in `structural_checks.rs`). `**/*` overlaps all; leave it.
- A regenerated entry is skipped per entry. A stage whose `files:` holds one regenerated entry and one ordinary entry still overlaps on the ordinary one. A filter by stage fails the second test above.
- `is_regenerated` matches the entry text against the globs textually: `web/dist/**` matches the glob `web/dist/**`. Verify with the first test before relying on it for a nested entry such as `web/dist/app.js`; report what it does.
- `structural_checks.rs` stays under 400 lines; `validation.rs` under 400. New production code goes in `glob_scope.rs`.
- Deleted files leave no `mod` line behind: a stale `mod` line fails the build.
- `cargo fmt --check` runs in the stage acceptance: format what you touch.
- Plan files under `doc/plans/` keep their worker tables as plain text. Do not edit them.

## Report back

Files changed (the complete list, new and deleted marked), the deleted and changed test names for the integrity paragraph, any plan 1 or plan 2 name that moved or was absent, how `plan_shape` and `shape_of` read at the base and what you changed, where `plan_setup.rs` took its list from, doctrine sentences this makes false and leaves for the doctrine stage (the skill text that says verify parses the "Files owned" cell, the Tier-cell sentences, README "a claim outside the stage's declared"), and anything unresolved.
