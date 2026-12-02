# file-shape / T1: plan validation split

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md`. Paths are relative to `loom/`. No git, no `.loom/`; run no test that needs a git fixture, tmux, network or a confined child.

## Goal

`src/plan/schema/validation.rs` (1062 lines; `validate` 353, `validate_structural_preflight` 196, `check_cross_stage_wiring_coverage` 66) becomes a short dispatcher over files that each own one rule group. The parser's inline test modules move out. Every error and warning keeps its text and its position in the output list.

## Files owned

`src/plan/schema/**` and `src/plan/parser/**`. Create under `src/plan/schema/validation/`: `sandbox_rules.rs`, `plan_rules.rs`, `stage_rules.rs`, `stage_content_rules.rs`, `goal_checks.rs`, `preflight_stage.rs`, `wiring_warnings.rs`. Create `src/plan/parser/tests.rs` and `src/plan/parser/extraction_tests.rs`. Extend `src/plan/schema/validation/preflight_commands.rs`. You edit no file outside these two directories, and no other unit edits a file inside them.

## Read only

`src/plan/schema/validation/order_contract_tests.rs` (frozen contract, written before this stage; never edit it). It validates three plans and compares each full message list to a recorded list: a plan with an empty stage name, a duplicate implementer, an unknown dependency and a traversing `working_dir`; a plan whose only defect is a dependency cycle between two stages; and a plan of version 3 with stages `a` and `b`, where `a` has no acceptance, artifacts or goal checks, sets `bug_fix: true` without `regression_test` and lists `skills: [""]`, and `b` has an empty name (the recorded order is the plan group, `a` goal rule, `a` late rules, `b` identity, then the declared-skills error of `a`). It also calls `stage_rules::push_stage_errors` on a stage with an empty id. The third plan is what pins the order between rule groups: your `validate` runs the groups in exactly the order of step 6. `src/plan/schema/validation/dependency_cycles.rs`, `acceptance_command.rs`, `criterion_hazards.rs`.

## Start from

Entry symbols: `validate`, `validate_structural_preflight`, `check_cross_stage_wiring_coverage` in `src/plan/schema/validation.rs`; the inline `mod tests` of `src/plan/parser/mod.rs` and `extraction.rs`. Re-derive the lists before you start; the tree changed in earlier stages.

```bash
rg -n '^(file|function) src/plan/(schema|parser)/' maintainability-baseline.txt
rg -n '^(pub )?(pub\(\w+\) )?mod |^pub use|^use ' src/plan/schema/validation.rs
```

Production rows today: `file src/plan/schema/validation.rs`, `function ... validate`, `validate_structural_preflight`, `check_cross_stage_wiring_coverage`, `file src/plan/parser/extraction.rs 409`, `function src/plan/parser/mod.rs test_parse_plan_with_all_fields 74`. The `mod` list of `validation.rs` may differ from the list below (the hook-engine stage moved the shell lexer to `src/parser/shell_lex.rs`); keep whatever `mod` lines exist and do not recreate a deleted one.

## Steps

1. `sandbox_rules.rs`: move `validate_excluded_commands`, `validate_glob_pattern`, `validate_domain_pattern`, `validate_filesystem_config`, `validate_network_config`, `validate_sandbox_config`, `validate_stage_sandbox_config`, and the recommendation group (`check_sandbox_recommendations`, `warn_ignored_knowledge_denies`, `warn_knowledge_deny_write`). `validate_sandbox_config` and `validate_stage_sandbox_config` are `pub(super)`. `check_sandbox_recommendations` stays `pub`; `validation.rs` keeps `pub use sandbox_rules::check_sandbox_recommendations;` beside the existing `pub use knowledge_recommendations::check_knowledge_recommendations;`, because `src/plan/schema/mod.rs` and tests import it at `validation::`.
2. `plan_rules.rs`: move `check_ceiling_minimum` (`pub(super)`) and `check_plan_ceiling_minimums`; add `pub(super) fn push_plan_errors(metadata: &LoomMetadata, stage_ids: &HashSet<&String>, errors: &mut Vec<ValidationError>)` holding, in this order: unsupported version, `v2_fields::push_v2_field_errors`, `validate_sandbox_config` on the plan sandbox, `check_plan_ceiling_minimums`, "No stages defined", "Duplicate stage IDs detected".
3. `stage_rules.rs`: add `pub(super) fn push_stage_errors(stage: &StageDefinition, stage_ids: &HashSet<&String>, errors: &mut Vec<ValidationError>) -> bool` (the contract test calls it as `super::stage_rules::push_stage_errors`, so keep this exact name, parameter order and `pub(super)` reach; declare `mod stage_rules;` privately in `validation.rs`). It covers the per-stage rules from identity through the truth checks and returns `false` only when the stage id is empty and nothing else was checked. Order inside it, one private helper per group: empty id (push "Stage ID cannot be empty" with `stage_id: None` and `return false` before any other rule), `validate_id`, empty name, empty `implementers`, duplicate lanes, `working_dir` traversal and absolute path, dependencies (an invalid dependency id `continue`s past the unknown and self checks), `acceptance_command::push_acceptance_errors`, `criterion_hazards::push_hazard_errors`, then the three functions of step 4 in order; return `true`. Add `pub(super) fn push_late_stage_errors(stage, errors)`: `validate_stage_sandbox_config`, the bug_fix and regression checks of step 4, and `check_ceiling_minimum("context_ceiling_tokens", stage.context_ceiling_tokens, Some(&stage.id), errors)`, which is the last rule of the function. `StageDefinition` has no `removed_context_budget` field (`rg removed_context_budget src` prints nothing), so no error for it exists. `MIN_CONTEXT_CEILING_TOKENS` is used by `check_ceiling_minimum`, so its `use crate::models::constants::MIN_CONTEXT_CEILING_TOKENS;` line moves to `plan_rules.rs` with that function and leaves `validation.rs`.
4. `stage_content_rules.rs`: `push_artifact_errors`, `push_wiring_errors`, `push_truth_check_errors` (moved with its body unchanged, called for `before_stage` then `after_stage`), `push_bug_fix_errors`, `push_regression_test_errors`. All `pub(super)`, each under 50 lines.
5. `goal_checks.rs`: `pub(super) fn push_goal_check_errors(stage, all_stages: &[StageDefinition], errors)` holding the rule that standard and integration-verify stages need acceptance or a goal check, and the leaf-stage rule that reads every stage. Split into `push_goal_backward_errors` and `push_leaf_stage_errors`; the second takes `any_integration_verify_stage_wires` from step 8. `resolved_type` comes from `detect_stage_type(stage)`.
6. `validation.rs` keeps only: module doc, `mod` lines, `pub use` lines, `validate` and `validate_structural_preflight`. Next to the `mod` lines it already has, declare privately `mod sandbox_rules;`, `mod plan_rules;`, `mod stage_rules;`, `mod stage_content_rules;`, `mod goal_checks;`, `mod preflight_stage;` and `mod wiring_warnings;`; the `pub(super)` functions inside them are reached through these paths by `validation.rs` and by each other (`super::stage_content_rules::..`), and the two `pub use` lines of steps 1 and 8 keep the public paths. `validate` calls exactly three per-stage functions, in this order: `stage_rules::push_stage_errors` (identity through the truth checks), `goal_checks::push_goal_check_errors` (the goal rule, which reads all stages) and `stage_rules::push_late_stage_errors`. It runs: build `stage_ids`; `plan_rules::push_plan_errors`; for each stage `if !stage_rules::push_stage_errors(..) { continue }`, `goal_checks::push_goal_check_errors`, `stage_rules::push_late_stage_errors`; then `check_declared_skills` errors; then `dependency_cycles::finish` as the last expression. Keep `pub fn validate(metadata: &LoomMetadata) -> Result<(), Vec<ValidationError>>`.
7. `preflight_stage.rs`: `pub(super) fn push_stage_warnings(stage, warnings)` calling in this order: `warn_workdir_prefix_in_acceptance`, `warn_ungrantable_acceptance` (moved as is), `warn_weak_wiring`, `warn_unpaired_checks` (both before/after cases), `warn_missing_bookends`, `warn_ultracode_on_knowledge_stage`, `warn_codex_lane_misuse`. `resolved_type` is computed once and passed to the three helpers that need it. Add `warn_repo_paths(stage, root, warnings)` to `preflight_commands.rs` (the repo-root block: per-criterion `warn` call, then the double-path artifact, wiring-source and regression-file checks). `validate_structural_preflight` runs: the stage loop calling `push_stage_warnings`; `check_cross_stage_wiring_coverage`, `check_file_ownership`, `check_worker_granularity`, `check_declared_skills(..).warnings`, in that order; then, when `repo_root` is non-empty, the loop over stages calling `warn_repo_paths`.
8. `wiring_warnings.rs`: move `check_wiring_pattern_quality` (`pub(crate)`) and `check_cross_stage_wiring_coverage` (`pub`; `validation.rs` keeps `pub use wiring_warnings::check_cross_stage_wiring_coverage;` because `v2_lints/wiring_definition_tests.rs` imports it). Extract `pub(super) fn any_integration_verify_stage_wires(stages) -> bool` (stage type is integration-verify and it has wiring or wiring tests) and `forward_dependents(stages)`; both copies of the integration-verify predicate (coverage function and leaf rule) use the first. The coverage function ends under 50 lines.
9. `src/plan/parser/mod.rs`: first shrink the ledgered test `test_parse_plan_with_all_fields` (74 lines), then move `mod tests { .. }` to `src/plan/parser/tests.rs`, leaving `#[cfg(test)] mod tests;`. The test is one markdown fixture literal (about 43 lines), one `PathBuf`, one `parse_plan_content` call and 26 lines of assertions. Add a helper `fn all_fields_plan() -> &'static str` above the test in `tests.rs` that returns the raw string literal, copied byte for byte from the `let content = r#"..."#;` statement (the literal starts with a newline after `r#"` and ends with the newline before `"#`). The test begins `let content = all_fields_plan();`, keeps the `PathBuf` and `parse_plan_content` lines, and every `assert_eq!` and its comments stay as written; the function ends near 31 lines. No other test of the module changes. `extraction.rs`: move its inline tests to `extraction_tests.rs` with `#[cfg(test)] #[path = "extraction_tests.rs"] mod tests;`.
10. `rustfmt --edition 2021` on every file you touched; `cargo check --all-targets`.

## Traps

- `dependency_cycles::finish` returns `Err(errors)` when any earlier error exists and builds the graph only on a clean list, so it runs last and a plan with other errors never reports a cycle.
- The empty-id `continue` guards every per-stage rule, including the goal and late rules.
- Do not unify the four path-traversal messages ("cannot contain", "contains", "#N source", regression file); tests pin each wording.
- `validation_tests.rs:36` expects exactly one error for version 3; no moved rule may fire on that fixture.
- `validation.rs` already holds `#[cfg(test)] mod order_contract_tests;` when this stage starts (the contract session added it). Keep that line among the `mod` lines; never write the module file.
- The cycle check runs only on an otherwise clean list, so the contract's second plan sees a cycle error only if your `validate` still ends in `dependency_cycles::finish` with every other error pushed before it.
- Warnings keep their per-stage grouping: all warnings of stage A precede those of stage B.

## Done when

`validation.rs` is under 150 lines, no file you wrote passes 360 lines, no function passes 50. Contract `validation-errors-keep-their-order` passes. `cargo test --test maintainability` lists all six rows above as stale, including the one of `test_parse_plan_with_all_fields`, which is under 50 lines in `src/plan/parser/tests.rs` (the ledger never gains a row).

## Proof

```bash
cargo check --all-targets
cargo test --lib plan::schema::
cargo test --lib plan::parser::
cargo test --test maintainability
```
