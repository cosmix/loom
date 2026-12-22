Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# Stage single-stage, worker w1-lints (lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you; why: test iteration over lint fixtures)

Builds S1 and S2 of common.md: the verify lint accepts a plan with one standard stage and no integration-verify stage, and the whole-suite warning skips that stage's acceptance and reads unit checks in every standard stage. About 30 minutes. Wave 1, beside w2-runtime.

## Files you own

- `loom/src/plan/schema/detect.rs`
- `loom/src/plan/schema/validation/v2_lints/bookends.rs`
- `loom/src/plan/schema/validation/v2_lints/contracts.rs`
- `loom/src/plan/schema/validation_suite.rs`
- `loom/src/plan/schema/validation/preflight_stage.rs`
- `loom/src/plan/schema/tests/v2_lint_bookend_tests.rs`
- `loom/src/plan/schema/tests/validation_suite_tests.rs`
- `loom/src/plan/schema/tests/v2_contract_lint_tests.rs` (only if a hit of the search in step 8 needs it)

## Files you read only

- `loom/src/plan/schema/validation.rs`: NOT yours. The sibling stage units-verify edits it. Stage compiled-skeleton already switched its call to `preflight_stage::push_stage_warnings_in_plan(stage, stages, &docs, &mut warnings)`. You never edit this file.
- `loom/src/plan/schema/tests/mod.rs` (helpers `make_stage`, `plan`, `stage`, `matching`), `loom/src/models/stage/checks.rs` (`AcceptanceCriterion`).

## Code map (read at d1f0d20c6)

- `detect.rs`: `detect_stage_type(&StageDefinition) -> StageType`, `detect_stage_type_from_id_name`. `mod.rs` re-exports both: `pub use detect::{detect_stage_type, detect_stage_type_from_id_name};`.
- `v2_lints/bookends.rs`: `check(ctx, out)` builds `stage_types` and `index_by_id` and calls `check_distill(...)` and `check_verify(stages, &stage_types, &index_by_id, out)`. `check_verify` pushes "is not an ancestor of any integration-verify stage, so its merged code is never verified" (`error_in_v2` true) for each Standard stage that no integration-verify stage depends on, transitively. The file imports `LintContext`, `LintFinding`, `StageDefinition`, `StageType`, `detect_stage_type`, `transitive_dependencies`. The module doc says each standard stage needs a later integration-verify stage: reword it.
- `v2_lints/contracts.rs`: `check_full_test_run(stage, repo_root, out)` computes `cwd = repo_root.map_or_else(|| PathBuf::from(&stage.working_dir), |root| root.join(&stage.working_dir))` and tests each criterion with the private `runs_full_suite(command: &str, cwd: &Path) -> bool`.
- `validation_suite.rs`: `warn_full_suite_outside_integration_verify(stage, resolved_type, warnings)` (pub(super)): integration-verify branch calls `warn_subsumed_filtered_runs` and returns; otherwise one warning per acceptance criterion whose `classify(command)` is a full run. `classify(command, Path::new(LINT_CWD))` here is this file's private fn returning `Option<Run>` with fields `full` and `adapter`.
- `validation/preflight_stage.rs`: at the stage base (built by stage compiled-skeleton) `push_stage_warnings_in_plan(stage, stages, root, warnings)` exists and calls `push_stage_warnings(stage, root, warnings)`, ignoring `stages`; an inline `mod tests` holds one test comparing the two entries. `push_stage_warnings` (pub(super)) calls `warn_ungrantable_acceptance(stage, root, warnings)`, whose last statement calls `warn_full_suite_outside_integration_verify(stage, detect_stage_type(stage), warnings)`.
- `validation.rs` (read only): `validate_structural_preflight` runs `for stage in stages { preflight_stage::push_stage_warnings_in_plan(stage, stages, &docs, &mut warnings); }` (built by stage compiled-skeleton).
- Unit type (compiled-skeleton, merged before this stage): `StageDefinition.units: Vec<UnitSpec>`; `UnitSpec { id: String, check: Vec<AcceptanceCriterion>, .. }`, re-exported from `crate::plan::schema`. `AcceptanceCriterion::command()` gives the command string.

Read this map again at the stage base before your first edit. Anchor every edit by symbol or sentinel phrase, never by line number. Report any name that moved.

## Route for the sole-stage flag (settled)

The function `push_stage_warnings_in_plan` and its call in `validation.rs` exist at the stage base. You fill its body in `preflight_stage.rs`, computing the sole-stage flag from the `stages` slice, and edit nothing in `validation.rs`.

## Pinned signatures

```rust
// detect.rs, re-exported from crate::plan::schema
/// True when `own` is Standard and `all` holds exactly one Standard and no IntegrationVerify stage.
pub fn is_sole_standard_stage(own: StageType, all: impl IntoIterator<Item = StageType>) -> bool {
    let mut standard = 0;
    for kind in all {
        match kind {
            StageType::IntegrationVerify => return false,
            StageType::Standard => standard += 1,
            _ => {}
        }
    }
    own == StageType::Standard && standard == 1
}

// contracts.rs
pub(super) fn runs_full_suite(command: &str, cwd: &Path) -> bool;

// bookends.rs (private)
fn check_verify(ctx: &LintContext<'_>, stages: &[StageDefinition], stage_types: &[StageType], index_by_id: &HashMap<&str, usize>, out: &mut Vec<LintFinding>);

// validation_suite.rs
pub(super) fn warn_full_suite_outside_integration_verify(stage: &StageDefinition, resolved_type: StageType, sole: bool, warnings: &mut Vec<String>);

// preflight_stage.rs
pub(super) fn push_stage_warnings_in_plan(stage: &StageDefinition, stages: &[StageDefinition], root: &DocsRoot, warnings: &mut Vec<String>);
// push_stage_warnings(stage, root, warnings) stays only if step 6 finds another caller
```

## Steps

1. `detect.rs`: `is_sole_standard_stage` exists with the pinned body, built by stage `compiled-skeleton` and re-exported from `loom/src/plan/schema/mod.rs`, which you do not edit. If it is absent, stop and report. You add the predicate's tests beside it.
2. `contracts.rs`: change `fn runs_full_suite` to `pub(super) fn runs_full_suite`.
3. `bookends.rs`: give `check_verify` the `ctx: &LintContext<'_>` parameter (first) and pass `ctx` from `check`. Before the existing ancestor loop: when `is_sole_standard_stage(StageType::Standard, stage_types.iter().copied())` holds, find the one Standard stage, call a new helper `sole_stage_findings(ctx, stage, out)`, and return (the ancestor loop is skipped; with one Standard stage and no integration-verify stage it would flag it). A plan with two Standard stages and no integration-verify stage, or with any integration-verify stage, reaches the ancestor loop unchanged. `sole_stage_findings` (under 50 lines) pushes up to two findings, both `LintFinding::in_stage(stage, message, true)`:
   - when no criterion in `stage.acceptance` satisfies `runs_full_suite(criterion.command(), &cwd)`, with `cwd = ctx.repo_root.map_or_else(|| PathBuf::from(&stage.working_dir), |root| root.join(&stage.working_dir))` (the same expression `check_full_test_run` uses; confirm the field name `repo_root` on `LintContext` by reading it): message `is the only standard stage and no integration-verify stage follows it, so it must list an acceptance command that runs a whole test suite (such as \`cargo test\`, \`pytest\` or \`go test ./...\`)`;
   - when `stage.code_review` is `None` or its `dimensions` is empty: message `is the only standard stage and no integration-verify stage follows it, so it must carry code_review.dimensions`.
   Import `runs_full_suite` from the sibling module (`super::contracts::runs_full_suite`; check how `bookends.rs` and `contracts.rs` are declared in `v2_lints/mod.rs`). Reword the module doc: each standard stage needs a later integration-verify stage unless it is the only standard stage and no integration-verify stage exists.
4. `validation_suite.rs`: add the `sole: bool` parameter. Order inside: the integration-verify branch unchanged; then, unless `sole`, the existing per-criterion loop unchanged; for `sole`, one warning per acceptance criterion that is a full run and lacks the `exclusive` mark (the string form has none; the map form carries `TruthCheck.exclusive`), exactly: `Stage '{stage}': Acceptance criterion #{n} is this plan's whole-suite run and shares the checkout with the stage's other criteria; mark it exclusive: true.`; then, in both cases, a second loop over `stage.units` and each `unit.check` (index `n` from 1) with the same `classify(command, Path::new(LINT_CWD)).filter(|run| run.full)`. Unit warning text, exactly: `Stage '{stage}': Unit '{unit}' check #{n} runs the whole test suite ({adapter}) '{head}'; prove the unit with a filtered run and leave the unfiltered suite to {gate}.` where `{gate}` is `this stage's gate` for `sole` and `the integration-verify stage` otherwise. The sole stage is no exception for a unit check: `loom test` refuses a whole-suite command in every standard stage (`host_verify/test_jobs/refusals.rs`), so a silent lint would approve a check that never runs. With `head = truncate_for_display(command, 80)` and `adapter = run.adapter.name()`. Move the loops into small helpers so each function stays under 50 lines and the file under 400 lines. Update the doc comment (it names the caller).
5. `preflight_stage.rs`: fill the body of the existing `push_stage_warnings_in_plan` (replace its `push_stage_warnings` call and the ignored slice). It computes `types: Vec<StageType> = stages.iter().map(detect_stage_type).collect()` and `sole = detect_stage_type(stage) == StageType::Standard && is_sole_standard_stage(StageType::Standard, types.iter().copied()) && stage has a code_review with non-empty dimensions`, then runs the body of today's `push_stage_warnings` with `sole` threaded into `warn_ungrantable_acceptance(stage, root, sole, warnings)`, which passes it to `warn_full_suite_outside_integration_verify`. The skip needs the dimensions: a one-stage fixture without `code_review` must keep its warning (three existing tests rely on it).
5a. Same file: `warn_workdir_prefix_in_acceptance` and `warn_ungrantable_acceptance` read `stage.acceptance` alone. Give both one private `fn labelled_commands(stage: &StageDefinition) -> Vec<(String, &str)>`: every acceptance command under `Acceptance criterion #<n>`, then every unit check under `Unit '<unit>' check #<n>`, and use the label where the message says `Acceptance criterion #{}`. The text for an acceptance criterion stays byte for byte. The other warnings of `warn_ungrantable_acceptance` that read a command take the same list.
6. `validation.rs` is not yours and needs no edit. Check the callers of `push_stage_warnings` with `loom map --impact push_stage_warnings` and `rg -n 'push_stage_warnings\\b' loom/src` (the name without the `_in_plan` suffix). When nothing but the inline test of compiled-skeleton calls it, remove the function; otherwise keep it as the function the other caller uses and have both entries share one body. Report which.
7. Inline tests: the existing `#[cfg(test)] mod tests` at the end of `preflight_stage.rs` (compiled-skeleton, test `the_plan_aware_entry_matches_the_old_one_for_two_stages`, `DocsRoot::default()` as root, `make_stage` from `crate::plan::schema::tests`) compares the two entries. Keep it in one module with your tests; when you remove `push_stage_warnings`, rewrite that test to compare the warnings of the two-stage plan with an explicit expected list, so no test is deleted. Add short tests that assert the sole-stage skip through `push_stage_warnings_in_plan` directly (the file stays under 400 lines, else tell the main agent).
8. Frozen tests. Search `rg -n 'NOT_VERIFIED|not an ancestor of any integration-verify' loom/src loom/tests`: hits are `v2_lint_bookend_tests.rs` (its test has an integration-verify stage; stays), `bookends.rs` and `loom/tests/doctrine_guard_contracts.rs` (not yours; do not edit; if its plan has one standard stage and expects the old finding, report it). Also `rg -n 'is not an ancestor' loom/src/plan/schema/tests`. Any hit in your files that builds a one-standard-stage plan with no integration-verify stage and expects the ancestor finding is rewritten to the new rule. The existing tests `test_preflight_warns_on_full_suite_run_for_standard_stage`, `a_long_full_suite_command_is_cut_with_an_ellipsis_in_the_warning`, `go_benchmarks_warn_on_standard_stages` pass one stage without `code_review` and stay green unchanged. No test is deleted.

## Tests

`v2_lint_bookend_tests.rs` (use `node`, `plan`, `matching`, `stage_ids`, `assert_severity`; set `code_review` and `acceptance` on the stage; match findings by the substring "no integration-verify stage follows"). Loop each whole-suite test over three commands, `cargo test`, `pytest` and `go test ./...`, with `working_dir` ".":
- `a_sole_standard_stage_with_a_suite_and_dimensions_passes_verify`: bootstrap, one standard stage with dimensions ["correctness"] and the command, distill: zero findings from the bookend lint for each command. Rejects a lint that still demands integration-verify.
- `a_sole_standard_stage_without_a_suite_command_is_flagged`: acceptance `cargo test --lib x::` (and `pytest tests/test_x.py`, `go test ./pkg/x`): exactly one finding, stage id the stage, text contains "whole test suite". Rejects a lint that skips the suite rule.
- `a_sole_standard_stage_without_dimensions_is_flagged`: suite command, no `code_review`: one finding containing "code_review.dimensions"; same with empty `dimensions`.
- `two_standard_stages_without_integration_verify_still_fail`: stages `a`, `b` (b depends on a), distill: two findings containing NOT_VERIFIED. Rejects a lint that exempts standard stages whenever no integration-verify stage exists.

`validation_suite_tests.rs` (through `validate_structural_preflight(&[...], None)`, which reaches `push_stage_warnings_in_plan` through the call built by compiled-skeleton):
- `the_sole_stage_with_dimensions_draws_no_whole_suite_warning`: one stage, `code_review.dimensions` set, each of the three commands: no warning contains "runs the whole test suite" (map form, `exclusive: true`). Rejects a warning that is not skipped.
- `a_sole_stage_without_dimensions_keeps_the_warning`: same stage without `code_review`: the warning is present. Rejects a skip that ignores the dimensions.
- `a_unit_check_that_is_a_whole_suite_command_warns_in_a_standard_stage`: two standard stages (sole false), the first with a unit `u1` whose `check` is each of the three commands: a warning contains "Unit 'u1' check #1 runs the whole test suite" and the stage id. Rejects a warning that ignores unit checks.
- `a_unit_check_in_the_sole_stage_warns_too`: one stage with dimensions and a unit check `pytest` (then `cargo test`, `go test ./...`): a warning with "Unit 'u1' check #1 runs the whole test suite" and "this stage's gate". Rejects a skip that covers more than the acceptance.
- `the_sole_stage_suite_must_be_exclusive`: the sole stage with dimensions and a bare whole-suite command, for each of the three: one warning holding `mark it exclusive: true`; the map form with `exclusive: true`: none; a scoped command: none. Rejects a suite that runs beside the stage's other criteria unnoticed.
- `a_unit_check_draws_the_command_lints`: a stage with `working_dir` `web` and a unit check `bunx vitest run web/src/a.test.ts`, and one whose unit check is `docker ps`: warnings that name `Unit 'u1' check #1`; the same commands in `acceptance` keep today's text. Rejects lints that read the acceptance alone.
- `a_unit_check_in_integration_verify_draws_no_unit_warning`: integration-verify stage with a unit check of a full run: no "Unit 'u1'" warning (the integration-verify branch is unchanged).

Fixtures are the three command sets above (Rust, Python and Go flavoured one-stage plans), not one language.

## Checks to run

```bash
rustfmt --check --edition 2021 loom/src/plan/schema/detect.rs loom/src/plan/schema/validation_suite.rs loom/src/plan/schema/validation/preflight_stage.rs loom/src/plan/schema/validation/v2_lints/bookends.rs loom/src/plan/schema/validation/v2_lints/contracts.rs
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::v2_lint_tests::bookend_lints
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::validation_suite_tests
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::v2_contract_lint_tests
```

## Traps

- The lint files are under `loom/src/plan/schema/validation/v2_lints/`; `validation_suite.rs` is in `loom/src/plan/schema/` (design report, trap 1).
- `check_verify` is called from `bookends.rs` `check`, not from `mod.rs`.
- The finding text keeps "no integration-verify stage follows" so one test matches both findings.
- The new rule is the only exemption: any integration-verify stage in the plan restores the old behaviour.
- `knowledge-distill` stays required: `check_distill` is unchanged.
- The skip in the warning needs dimensions; without them three existing tests flip.
- Finding and warning texts name `cargo`, `pytest` and `go` together; add no other toolchain name outside tests.
- `validation.rs` already calls `push_stage_warnings_in_plan`: never edit it, and keep that function name and signature.

## Report back

Files changed; whether `push_stage_warnings` was removed or kept and why; every name that moved; any hit of step 8 outside your files; anything unresolved.
