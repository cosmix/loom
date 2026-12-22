Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# Stage single-stage, worker w2-runtime (lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you; why: reads plan 1's host_verify code at the stage base)

Builds S3 and S4 of common.md: the confirming completion of a sole standard stage, and its review dimensions in the stage signal. About 25 minutes. You start beside w1-lints. It calls `is_sole_standard_stage`, which stage `compiled-skeleton` builds in `loom/src/plan/schema/detect.rs` and re-exports from `loom/src/plan/schema/mod.rs`; if `rg -F is_sole_standard_stage loom/src/plan/schema/detect.rs` finds nothing when you start, stop and tell the main agent.

## Files you own

- `loom/src/fs/stage_store/sole_standard.rs` (new; the foundation may have created it empty and declared `mod sole_standard;` in `mod.rs`)
- `loom/src/fs/stage_store/mod.rs` (declaration and re-export only)
- `loom/src/host_verify/child_results.rs` (plan 1's file; a condition, see the code map) and its child module `loom/src/host_verify/child_rerun.rs` (174 lines at d1f0d20c6; step 0)
- `loom/src/orchestrator/signals/generate.rs` (one guard)
- `loom/src/orchestrator/signals/v2_section_tests.rs`
- `loom/src/host_verify/sole_stage_tests.rs` (new; the stage's main agent declared it at the end of `loom/src/host_verify/child_results.rs` as `#[cfg(test)] #[path = "sole_stage_tests.rs"] mod sole_stage_tests;`)

- `loom/src/host_verify/test_jobs/refusals.rs` (one refusal text)

## Files you read only

- `loom/src/host_verify/mod.rs` (`JobKind`, `GateJob`; a sibling stage owns this file and you never edit it: your test module is declared from `child_results.rs`, and if that line is absent, tell the main agent), `loom/src/fs/stage_store/persistence.rs` (`list_all_stages`, `save_stage`, `create_stage`), `loom/src/plan/schema/detect.rs`, plan 1's `loom/src/host_verify/results.rs` (condition).

## Code map (read at d1f0d20c6)

- `fs/stage_store/persistence.rs`: `pub fn list_all_stages(work_dir: &Path) -> Result<Vec<Stage>>`; `pub fn save_stage(stage, work_dir)`; `pub fn create_stage(stage, work_dir)`. `init` writes one stage record per plan stage.
- `orchestrator/signals/generate.rs`: `pub(super) fn append_stage_feedback(content: &mut String, stage: &Stage, work_dir: &Path)`. Its last block is `if matches!(stage.stage_type, StageType::IntegrationVerify) { if let Some(section) = stage.code_review.as_ref().and_then(render_review_dimensions) { content.push_str(&section); ensure_trailing_newline } }`. `render_review_dimensions` returns `None` for empty `dimensions` and otherwise starts the section "## Review Dimensions". The file imports `crate::models::stage::{Stage, StageType}`.
- `orchestrator/signals/v2_section_tests.rs`: helpers `v2_stage()`, `v2_stage_of(StageType)`, `render(stage, work_dir)`; `tempfile::TempDir`, `serial_test::serial` already imported.
- Plan 1: `loom/src/host_verify/results.rs` holds `classify(results, stage_type, kind, tree, forced) -> RunClass` with `RunClass::Confirming`. `loom/src/host_verify/child_results.rs` holds `open(job: &GateJob)`, which calls the private `plan_job(job, results, tree, keys)`; `plan_job` holds the one call site of `classify` and, below it, a second test `job.stage.stage_type == StageType::IntegrationVerify` that turns a `Continued` completion not held on this tree into `RunClass::Confirming`. The file is 394 lines and gains the declaration of your test module and `effective_confirming_type` against the limit of 400, so step 0 moves two functions out first.
- Existing tests that touch the guard: `orchestrator/signals/tests.rs` (around the "## Review Dimensions" assertions, including a negative one) and `generate_feedback_tests.rs`. They run with an empty work dir; `is_sole_standard` must return false there (no records).

Read this map again at the stage base before your first edit. Anchor by symbol or sentinel phrase, never by line number. Report any name that moved.

## Pinned signatures

```rust
// loom/src/fs/stage_store/sole_standard.rs, re-exported from crate::fs::stage_store
/// True when `stage` is Standard and the stage records in `work_dir` hold exactly one
/// Standard and no IntegrationVerify stage. An unreadable store gives false: the
/// stage then behaves as a plain standard stage.
pub fn is_sole_standard(work_dir: &Path, stage: &Stage) -> bool;

// loom/src/host_verify/child_results.rs (private, beside open)
fn effective_confirming_type(work_dir: &Path, stage: &Stage) -> StageType;

// from w1-lints, crate::plan::schema
pub fn is_sole_standard_stage(own: StageType, all: impl IntoIterator<Item = StageType>) -> bool;
```

## Steps

0. Make room in `child_results.rs` before any other edit: move `rerun_note` and `record_by_name` with their docs, bodies unchanged, into `child_rerun.rs` as `pub(in super::super)` functions, and add both names to the re-export line `pub(super) use rerun::{rerun_of_criterion, run_by_name, ByName};`, so every caller (`apply_by_name`, `child_results_parallel.rs`, the tests of `host_verify`) keeps its path. `child_rerun.rs` drops `rerun_note` from its `use super::..` line; move the imports only the two functions use. If a name of the re-export is used by tests only, give it the `#[cfg(test)]` form `rerun_of` has.
1. `sole_standard.rs`: body of `is_sole_standard`: `match list_all_stages(work_dir) { Ok(all) => is_sole_standard_stage(stage.stage_type, all.iter().map(|record| record.stage_type)), Err(_) => false }`. Use `crate::plan::schema::is_sole_standard_stage` and `super::list_all_stages` (or the path `mod.rs` exports). `mod.rs`: ensure `mod sole_standard;` exists and add `pub use sole_standard::is_sole_standard;`. Check that `stage_store` is allowed to import `crate::plan::schema` (other files of `fs` do; if clippy or a layering test objects, report).
2. `child_results.rs`: add `effective_confirming_type`: returns `StageType::IntegrationVerify` when `is_sole_standard(work_dir, stage)` and `stage.stage_type` otherwise. In `plan_job`, compute `let stage_type = effective_confirming_type(job.work_dir, job.stage);` once, pass it to the one `classify` call, and use it in the second test below that call in place of `job.stage.stage_type` (`== StageType::IntegrationVerify`, which turns a `Continued` completion not held on this tree into `Confirming`): folding only the first leaves a sole stage's completion `Continued`. `classify` keeps its signature and its unit tests.
3. Read `results.rs` `classify` at the stage base: confirm the `IntegrationVerify` test is only on the `stage_type` argument, and that nothing else in `classify`, the plan-check code or the record reads the stage type for the confirming rule. If another place does, fold there too and report it. A `First` or `Continued` job of kind `Check` keeps the standard path (its first run starts as a standard stage's does); only completion kinds (`Complete`, `VerdictComplete`) confirm.
4. `generate.rs` `append_stage_feedback`: the guard becomes `if matches!(stage.stage_type, StageType::IntegrationVerify) || is_sole_standard(work_dir, stage)`. Import `crate::fs::stage_store::is_sole_standard`. Change nothing else in the signal code.
5. `test_jobs/refusals.rs`: `refuse_full_run` ends a whole-suite `loom test` in any standard stage with "the full suite runs in integration-verify", which a one-stage plan has not. Give it a parameter `sole: bool` (its one caller, `check`, passes `is_sole_standard(work_dir, stage)`): when true the clause reads "the full suite runs at this stage's gate (loom stage complete)". The other words and the example command stay; `contract_tests.rs` and `queue_tests.rs` of `test_jobs` assert `integration-verify` for a plain standard stage and stay unedited.

## Tests

`host_verify/sole_stage_tests.rs` (write stage records with `save_stage` or `create_stage` into a `TempDir` work dir; stage ids and commands are language neutral, so nothing here names a toolchain; the fixture plan of one stage and the plan of two use ids like `feature`, `api`, `verify`):
- `a_lone_standard_record_is_the_sole_stage`: records: Knowledge, one Standard, KnowledgeDistill: `is_sole_standard` true for the Standard record. Rejects an implementation that requires an integration-verify record.
- `a_second_standard_record_ends_it`: two Standard records: false for each.
- `an_integration_verify_record_ends_it`: one Standard and one IntegrationVerify record: false.
- `a_non_standard_stage_is_never_the_sole_stage`: the Knowledge record: false.
- `an_empty_store_is_not_the_sole_stage`: empty work dir: false. Rejects counting the passed-in stage when it has no record.
- `the_sole_stage_completion_classifies_as_confirming_and_a_passed_tree_does_not`: the fold. Build `results` and `tree` values with the helpers of plan 1's `results` tests (read them at the stage base; `loom map --outline loom/src/host_verify/results.rs`). Call `classify` with the type `effective_confirming_type` returns for the sole stage, `JobKind::Complete`: a tree with no passed full run gives `RunClass::Confirming`; the same tree after a passed full run gives a value that is not `Confirming`; the same call with the plain `StageType::Standard` gives `Continued` (or the value plan 1 names for a later standard run). Rejects a fold that always confirms and one that never does. If `effective_confirming_type` cannot be called from the test module (private), make it `pub(super)` and say so.

`test_jobs/refusals.rs` (inline `#[cfg(test)] mod tests`): `a_sole_stage_refusal_names_the_gate`: `refuse_full_run` over `cargo test`, `pytest` and `go test ./...`, each in a `TempDir` holding the manifest its adapter needs (read `full_suite_runner`), with `sole` true: the reason holds `this stage's gate` and not `integration-verify`; with `sole` false it holds `integration-verify`. Rejects one text for both.

`v2_section_tests.rs` (`#[serial]` like the neighbours):
- `the_sole_standard_stage_renders_review_dimensions`: records Standard `s1` (one record) in the work dir, `code_review` with dimensions ["correctness"]; call `append_stage_feedback` (reachable as `super::generate::append_stage_feedback`; use the path the neighbouring tests use) and assert "## Review Dimensions" is present. Add a second Standard record: absent. Add an IntegrationVerify record beside the one Standard: absent for the Standard stage; an IntegrationVerify stage still renders it. Rejects a guard that tests only the stage's own type, and one that ignores the records.
- Run the existing "## Review Dimensions" tests in `tests.rs`; they must stay green (empty work dir gives false).

## Checks to run

```bash
rustfmt --check --edition 2021 loom/src/fs/stage_store/sole_standard.rs loom/src/fs/stage_store/mod.rs loom/src/host_verify/child_results.rs loom/src/host_verify/child_rerun.rs loom/src/host_verify/sole_stage_tests.rs loom/src/host_verify/test_jobs/refusals.rs loom/src/orchestrator/signals/generate.rs
cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_results::sole_stage_tests
cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section::tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests
```

## Traps

- `classify` is plan 1's file: its pinned signature stays; fold the type in `plan_job`, never add a parameter (decision S3).
- The record load can fail: false, never a panic or an error to the caller.
- Dimensions render only after the guard change (design report trap 6); `render_review_dimensions` already returns `None` for empty dimensions.
- `commands/verify_timing.rs` refuses a `loom check` in a standard stage only while a writing worker of the session is out; no review round refuses it. The sole stage needs no change there.
- The generic code names no toolchain.

## Report back

Files changed; every name of plan 1 that moved; whether `classify` or other code reads the stage type elsewhere; anything for plan 5 (nothing expected); anything unresolved.
