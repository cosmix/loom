# shared-types / C4: one field list for Stage and StageDefinition

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`. Keep production files under 360 lines and functions under 45.

## Goal

`Stage::from_definition` and `definition_from_stage` each copy 33 same-named fields by hand, and `has_any_goal_checks` exists twice with a "keep both in sync" comment. After this change one macro holds the 33-field list and one function holds the goal-check rule. Neither struct changes, so no serialized stage file, plan YAML or wire shape changes.

## Files owned

- Create `loom/src/models/stage/shared_fields.rs`. Edit `loom/src/models/stage/mod.rs` and `loom/src/models/stage/methods.rs`.
- `loom/src/fs/stage_loading.rs`
- `loom/src/plan/schema/types.rs`
- No other row needs these files; `loom/src/plan/schema/mod.rs` is not yours and needs no edit.

## Read only

`loom/src/fs/tests_stage_loading_round_trip.rs` (its `build_full_stage_definition` is an exhaustive `StageDefinition` literal, so it stops compiling when a field is added without a decision), `loom/src/models/stage/methods_tests.rs` (`from_definition_copies_all_runtime_policy_fields`), `loom/src/models/stage/methods_v2_tests.rs`, `loom/src/plan/schema/tests/stage_goal_checks_tests.rs`.

## Start from

`Stage::from_definition` and `Stage::has_any_goal_checks` in `models/stage/methods.rs`; `definition_from_stage` in `fs/stage_loading.rs`; `StageDefinition::has_any_goal_checks` in `plan/schema/types.rs`. Reading and writing stage files lives in `crate::fs::stage_store` (the layering stage moved it from `src/verify/transitions/persistence.rs` and `serialization.rs`); this change does not touch it.

## Steps

1. Create `models/stage/shared_fields.rs` and declare it in `models/stage/mod.rs` as `pub(crate) mod shared_fields;`. It holds two items.
   - `macro_rules! copy_shared_stage_fields { ($from:expr => $to:expr) => {{ ... }}; }`, ended by `pub(crate) use copy_shared_stage_fields;`. The body binds `let (from, to) = (&$from, &mut $to);` and then assigns, one statement per field, `to.<f> = from.<f>.clone();` for these 26 fields: `id`, `name`, `description`, `summary`, `dependencies`, `parallel_group`, `acceptance`, `setup`, `files`, `artifacts`, `wiring`, `wiring_tests`, `dead_code_check`, `before_stage`, `after_stage`, `sandbox`, `regression_test`, `model`, `reasoning_effort`, `code_review`, `implementers`, `skills`, `contracts`, `harness`, `reachable`, `consumer_deferred`; and `to.<f> = from.<f>;` for these 7 `Copy` fields: `auto_merge`, `context_ceiling_tokens`, `plan_overview`, `execution_mode`, `bug_fix`, `ultracode`, `subagent_timeout_secs`. The macro direction does not matter: both structs name and type these 33 fields the same way. Put a doc comment on the macro that names the rule: a field that `Stage` and `StageDefinition` carry under one name and one type is listed here and nowhere else.
   - `pub(crate) fn declares_goal_checks(artifacts: &[String], wiring: &[WiringCheck], wiring_tests: &[WiringTest], dead_code_check: Option<&DeadCodeCheck>, regression_test: Option<&RegressionTest>, reachable: &[ReachableCheck]) -> bool`: true when any of the six is non-empty or `Some`. Same truth table as today's `StageDefinition::has_any_goal_checks`.
2. `StageDefinition::has_any_goal_checks` and `Stage::has_any_goal_checks` call `declares_goal_checks` (import `crate::models::stage::shared_fields::declares_goal_checks` in `plan/schema/types.rs`; `methods.rs` uses `super::shared_fields`). Delete the "keep both in sync" doc line.
3. `Stage::from_definition` becomes: `let mut stage = Self::default();` then `copy_shared_stage_fields!(definition => stage);` then only the fields that differ: `status` (Queued with no dependencies, else WaitingForDeps), `stage_type = detect_stage_type(definition)`, `plan_id`, `plan_version`, `ratchet_files`, `working_dir = Some(definition.working_dir.clone())`. `Stage::new` is `..Self::default()` plus a generated id, and the copied `id` overwrites that id, so `Self::default()` gives the identical result.
4. `definition_from_stage` becomes: `let mut definition = StageDefinition::default();` then `copy_shared_stage_fields!(stage => definition);` then `working_dir` (`stage.working_dir.clone().unwrap_or_else(|| ".".to_string())`) and `stage_type = Some(stage.stage_type)`. Keep the two existing comments on those two lines. Import the macro with `use crate::models::stage::shared_fields::copy_shared_stage_fields;`. Update the module doc comment: both directions share the macro.
5. Do not add a test file. `from_definition_copies_all_runtime_policy_fields` and the `fs::stage_loading::tests*` round trips already fail when a listed field is dropped; run them.

## Traps

- Keep `#[serde(deny_unknown_fields)]` on `StageDefinition`, `deserialize_persisted_reasoning_effort` on `Stage`, `Stage.working_dir` as `Option<String>` and the `detect_stage_type` call. The plan rejects nesting `StageDefinition` in `Stage` (serde forbids `deny_unknown_fields` with `flatten`).
- `Stage` has two `#[serde(flatten)]` members (`merge`, `tally`); do not touch them.
- Clippy `clone_on_copy` fires on `.clone()` of a `Copy` field, which is why the 7 `Copy` fields have their own lines. If clippy reports `field_reassign_with_default` on either `let mut` line, build the value with `let mut stage = Self::default();` followed directly by the macro statement only (no assignment between them).
- `models/stage/methods.rs` is in the size ledger (`loom/maintainability-baseline.txt`, 492 lines). Shrinking it is expected; the commit step lowers the row. Do not edit the ledger.
- `plan/amendment_fields.rs::sync_stage_from_definition` and `plan/graph/build.rs::node_from_definition` are separate, field-selective copies. Leave them.

## Done when

`rg -n 'stage\.(auto_merge|contracts|harness) = definition' loom/src` finds nothing. Both `has_any_goal_checks` bodies are one call. The stage-file round trips still pass byte for byte once the wave is complete (nothing that serialises `Stage` or `StageDefinition` changed). In your report, name the knowledge file that is now wrong: `doc/loom/knowledge/architecture/plan-lifecycle-and-fields.md` lists steps 3, 4 and 5 (add to `Stage`, copy in `from_definition`, `has_any_goal_checks` in both) of the add-a-field checklist; they become one step, "add the field name to `copy_shared_stage_fields`".

## Proof

The three frozen contract files of this stage reference items that the other wave-1 units create (`ClaudeUsage::resident`, `validation::lower_hex`, `FrontmatterError`), so the lib test target and `--all-targets` do not compile until all of them have landed. Prove your code with:

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
```

The test filters below run once the main agent says the wave is complete; do not run them before:

```bash
cargo test --manifest-path loom/Cargo.toml --lib models::stage::
cargo test --manifest-path loom/Cargo.toml --lib fs::stage_loading::
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::stage_goal_checks
```
