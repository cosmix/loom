# Brief: reachable-adjudication (codex sol)

Stage `approve-and-reachable-dispute` of the loom plan `PLAN-loom-priority-fixes`. Repository: the current checkout; Rust crate at `loom/`. You make the adjudicator able to judge a dispute over a stage's `reachable` list: accept a verdict that amends or deletes a reachable entry, refuse a delete not grounded in a test file, and brief the judge. Start after the `foundation` unit (it adds `CriterionField::Reachable` in `loom/src/models/dispute_criterion.rs`) has returned. The stage design is `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md` (read "Design", bullet "Reachable route, adjudication side"). Finish inside the 1500 s deadline.

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Every non-test source file stays at or under 400 lines and every function at or under 50 lines. `loom/src/orchestrator/adjudication/verdict.rs` is 396 lines today and must end shorter; `apply.rs` is 377. `cargo fmt` can add lines: leave a margin.
- Edit only the files listed under "Files you own". Never edit a file under "Read-only".
- Do not run git commands and do not touch `.loom/`. Do not mention any AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment write CLI placeholders (`<n>`, `<symbol>`) inside backticks. Literal braces inside `format!` strings are doubled.
- Import every cross-module function with `use` and call it by its bare name (`accept_question`, `build_reachable`): the stage's `reachable` checks follow bare-name calls only.
- Run only the check commands below. `loom map` answers from the base tree and misses earlier units' edits.

## Files you own

- `loom/src/orchestrator/adjudication/plan_patch.rs`
- `loom/src/orchestrator/adjudication/plan_patch_tests.rs`
- `loom/src/orchestrator/adjudication/verdict.rs`
- `loom/src/orchestrator/adjudication/apply.rs`
- `loom/src/orchestrator/adjudication/prompt.rs`
- `loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs` (new)
- `loom/src/orchestrator/adjudication/prompt/criterion_entry.rs`
- `loom/src/orchestrator/adjudication/prompt/tests_kinds.rs`

## Read-only

- `loom/src/models/dispute_criterion.rs`, `loom/src/models/dispute.rs` (`Citation { file, line, excerpt, claim }`, `DisputeKind::criterion`)
- `loom/src/plan/amendment.rs` (`AmendmentField::Reachable`, `AmendmentPatch::{Replace, Insert, Delete}`)
- `loom/src/plan/schema/types.rs` (`ReachableCheck { symbol, from, min_confidence, description }`)
- `loom/src/context/rank_source.rs` (`pub(crate) use paths::is_test_path`)
- `loom/src/orchestrator/adjudication/prompt/criterion.rs`, `criterion_artifacts.rs`
- Frozen contract, never edited, defines done: `loom/src/orchestrator/adjudication/reachable_verdict_contract_tests.rs` (id `reachable-delete-needs-a-test-citation`)

## Interfaces pinned

```rust
// plan_patch.rs
pub(super) fn accept_question(
    disputed: CriterionField,
    field: AmendmentField,
    patches: &[AmendmentPatch],
    citations: &[Citation],
    plan_patch_raw: &Value,
) -> Option<String>;
fn reachable_delete_question(
    field: AmendmentField,
    patches: &[AmendmentPatch],
    citations: &[Citation],
) -> Option<String>;

// prompt/criterion_reachable.rs
pub(super) fn build_reachable(
    input: &KindPromptInput<'_>,
    plan_path: &Path,
    indices: &[usize],
    owner: Option<&str>,
) -> Prompt;

// prompt/criterion_entry.rs: `owner_site` becomes pub(super).
```

## Steps

1. `plan_patch.rs`:
   - `admitted_fields`: arm `CriterionField::Reachable => "\"reachable\""`.
   - `normalize`: accept `Some("reachable") => AmendmentField::Reachable`; the unknown-field error lists `acceptance|wiring|wiring-tests|contracts|artifacts|reachable`.
   - `accept_question` returns, in this order: `Some(wrong_list(disputed, plan_patch_raw))` when `!admits(disputed, field)`; the duplicate-index question now in `verdict.rs` (move its text verbatim) when `duplicate_index(patches)` is `Some`; then `reachable_delete_question(field, patches, citations)`.
   - `reachable_delete_question`: `None` unless `field == AmendmentField::Reachable` and some patch is `AmendmentPatch::Delete`. Then `None` when any citation's `file` satisfies `crate::context::rank_source::is_test_path`; otherwise `Some` of: "Accept verdict deletes reachable entry <index>, but no citation names a test file. Delete a reachable entry only when a cited test executes the path from its `from` to its `symbol`; cite that test, or replace the entry with a `from` that `loom map --impact <symbol>` lists." (name the first deleted index).
   - Tests in `plan_patch_tests.rs`: `admitted_fields(Reachable)`; `normalize` of `{"field": "reachable", "patches": [{"op": "delete", "index": 1}]}`; `reachable_delete_question` with a `src/lib.rs` citation (a question), with `tests/test_reach.py` and with `pkg/reach_test.go` (none), and for a replace (none).
2. `verdict.rs` `validate_accept`: replace the `admits` check and the `duplicate_index` check with one `if let Some(question) = accept_question(disputed, field, &patches, &citations, &plan_patch_raw) { return needs_more_evidence(question); }`. Fix the `use super::plan_patch::{...}` line (`accept_question` imported by name; drop imports that became unused). The file must end shorter than 396 lines.
3. `apply.rs` `disputed_entry`: arm `CriterionField::Reachable => "reachable entry"`.
4. `prompt.rs` `build`: arm `CriterionField::Reachable => criterion_reachable::build_reachable(&input, plan_path, criterion_indices, owner_stage.as_deref())`; declare `mod criterion_reachable;` beside the other criterion builder modules and `use` the function by name if the file's style allows, else keep the `criterion_reachable::` path (the dispatch arm is not a `reachable` check target).
5. `prompt/criterion_reachable.rs`, modelled on `criterion_artifacts.rs` (same imports from `super::criterion`) plus the owner loading of `criterion_entry.rs` `build_wiring`:
   - `const NOUN: &str = "reachable entry";`. The list is `input.stage.reachable`, or the owner stage's `reachable` when `owner` is `Some` (load with `crate::fs::stage_store::load_stage`; an unreadable owner gives an empty list, so every index reads as gone), observed from `owner_site(input.site, &owner_stage)`.
   - Instructions: Your Job (entries `index_list(indices)` of the stage's, or `stage '<owner>''s`, `reachable` list; the agent says no correct work can satisfy them), `judge_not_fix()`, Step 1: `run_before_judging()`, then "Run `loom check <stage-id> --no-cache` from <site> and read its `[reachable n]` lines (an integration-verify stage prints them as `stage '<owner>': [reachable n]`); run it again while its first line reads `Host job: requested` or `pending`", `judge_every_failing(NOUN)`, then per disputed index a bash block `cd <site>` / `loom map --impact <symbol>` / `loom map --find-all <from>`, or the "no longer has an entry at index" paragraph when gone. Then: "A reachable entry passes when the source graph has a path of resolved call, reference, implements, extends, contains or import edges from a node named exactly `from` to a node named exactly `symbol`. The graph does not bind an import of the project's own package by name, a module-qualified call, a handler stored in a table or a call through a trait object, so an origin above such an edge cannot pass: the remedy is an origin `loom map --impact <symbol>` lists." Then `worktree_gone_warning(site)`, `what_the_run_decides()`, `verdict_rules(stage_id)`, `input.verdict_protocol(&verdict_schema())`.
   - `verdict_schema()`: `schema_json("\"reachable\"")`, then: "`field` must be `\"reachable\"`: a verdict on this dispute may amend only that `reachable` list. A patch `value` is a YAML mapping `{symbol: <name>, from: <caller>, description: \"<what it proves>\"}` with optional `min_confidence` (0.0 to 1.0). Prefer `replace` with a `from` that `loom map --impact <symbol>` lists. `delete` only when a test you cite in `citations` executes the path from `from` to `symbol`; a delete without a cited test file is sent back." then `PATCHES_RULE`.
   - Evidence: `Field: reachable`, `Indices: ...`, one `Disputed reachable entry <i>: symbol <s>, from <f> (<description>)` line per present index (backticks replaced by `'`), `push_dispute_header`, `push_entry_list(.., "Stage reachable entries (all)", indices, &lines)` with one `<symbol> from <from>: <description>` line per entry, `push_failure_context`, `push_plan_and_listing`.
   - Do not copy `criterion_artifacts.rs`'s glob-value paragraph or its `rg --files` observation (a reachable value is a mapping, not a glob).
6. `prompt/tests_kinds.rs`: a test building the prompt for a criterion dispute with `CriterionField::Reachable` and indices `[1]` on a stage with two reachable entries (follow the existing artifacts test there): the instructions contain `loom map --impact <symbol of entry 1>`, `"reachable"` in the schema, and the evidence contains `Disputed reachable entry 1`.

## Traps

- `loom/src/orchestrator/adjudication/artifacts_contract_tests.rs` and the existing verdict tests must still pass: the wrong-list and duplicate-index texts move unchanged.
- `is_test_path` is path-name based; do not add a second test-file rule.
- Until the other units return, the whole-crate check can show errors in files you do not own; they are not yours.
- `stage_service/dispute.rs` (owned by `budget-ledger`) has a fourth exhaustive `CriterionField` match that `foundation`'s new variant breaks; `budget-ledger` replaces it as its first step. Until that edit is written the lib does not compile, so check with the filtered command below and run your scoped tests (`cargo test --lib orchestrator::adjudication::`) only at the end, once the lib compiles.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'orchestrator/adjudication/(plan_patch|verdict|apply|prompt)'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/orchestrator/adjudication/plan_patch.rs loom/src/orchestrator/adjudication/plan_patch_tests.rs loom/src/orchestrator/adjudication/verdict.rs loom/src/orchestrator/adjudication/apply.rs loom/src/orchestrator/adjudication/prompt.rs loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs loom/src/orchestrator/adjudication/prompt/criterion_entry.rs loom/src/orchestrator/adjudication/prompt/tests_kinds.rs
wc -l loom/src/orchestrator/adjudication/verdict.rs loom/src/orchestrator/adjudication/apply.rs loom/src/orchestrator/adjudication/plan_patch.rs loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs
```

The first command must print nothing when you finish.

## Report

Write `report.md`: files changed; the output tail of each check command; line counts from `wc -l`; surprises; anything unresolved.
