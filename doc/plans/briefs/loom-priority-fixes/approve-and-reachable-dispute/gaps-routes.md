# Brief: gaps-routes (codex sol)

Stage `approve-and-reachable-dispute` of the loom plan `PLAN-loom-priority-fixes`. Repository: the current checkout; Rust crate at `loom/`. You make a failing `reachable` entry a disputable outcome everywhere an agent or an operator is told what to do about a failing completion: the block guard refuses and names the route, the failure guidance lists it, and integration-verify's re-run labels it and prints the owner dispute command. The stage design is `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md` (read "Design", bullets "Reachable route, verification side"). Start after the `foundation` unit has returned; the `gaps-verify` unit adds `unevaluated_gaps` beside you (a compile error naming it is expected until it returns). Finish inside the 1500 s deadline.

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Every non-test source file stays at or under 400 lines and every function at or under 50 lines. `loom/src/stage_service/control_block.rs` is 399 lines today: the net change must not add a line (removing two struct fields and their `is_empty` terms makes room). Check with `wc -l` after `cargo fmt`.
- Edit only the files listed under "Files you own". Never edit a file under "Read-only".
- Do not run git commands and do not touch `.loom/`. Do not mention any AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment write CLI placeholders (`<n>`) inside backticks. Literal braces inside `format!` strings are doubled.
- Import `unevaluated_gaps` and `verify_reachable` by name and call them by bare name; the stage's `reachable` check follows bare-name calls only.
- Run only the check commands below; do not run `cargo test`. `loom map` answers from the base tree and misses earlier units' edits.

## Files you own

- `loom/src/stage_service/control_block.rs`
- `loom/src/stage_service/control_block_gaps.rs` (its inline `mod tests` is yours; the `#[path = "control_block_gap_route_tests.rs"] mod route_tests;` line stays)
- `loom/src/verify/completion/guidance.rs`
- `loom/src/verify/completion/guidance_tests.rs`
- `loom/src/verify/completion/complete_verification_v2.rs`

## Read-only

- `loom/src/models/dispute_criterion.rs` (`CriterionField::GOAL_GAP_FIELDS`, `gap_label()`, `as_str()`, `entries_in(self, &Stage) -> usize`)
- `loom/src/verify/goal_backward/reachable.rs` (`gaps-verify` unit: `verify_reachable`, `unevaluated_gaps(checks: &[ReachableCheck], error: &anyhow::Error) -> Vec<VerificationGap>`)
- `loom/src/verify/completion/aggregated.rs` (`completed_definitions`; `stage_wiring_gaps` shows the owner dispute line shape)
- Tests another unit edits: `loom/src/stage_service/control_block_gap_route_tests.rs`, `loom/src/commands/stage/complete_verification_v2_tests.rs`
- Frozen contract, never edited: `loom/src/stage_service/reachable_route_contract_tests.rs` (id `failed-reachable-entry-refuses-a-block`: it expects the refusal to contain `dispute-criteria stage-blk --field reachable --criterion-index 1 --reason`)

## Interfaces pinned

- `control_block_gaps.rs`: `pub(super) fn failed_gaps(stage: &Stage, results: &[CriterionResult]) -> Vec<(CriterionField, Vec<usize>)>`: over `CriterionField::GOAL_GAP_FIELDS` in that order, the outcome prefix is `field.gap_label()`, the bound is `field.entries_in(stage)` (an index past the end of its list is dropped, as before), only non-empty lists are returned.
- `control_block.rs`: `DisputableFailures` replaces `artifacts`, `wiring`, `wiring_tests` with `gaps: Vec<(CriterionField, Vec<usize>)>`; `is_empty` checks `gaps.is_empty()`; `failures_in` fills it from `failed_gaps`.
- `gap_routes(stage_id, failed)` iterates `failed.gaps` and builds the text with `field.gap_label()` and `field.as_str()` (so the reachable route reads `--field reachable --criterion-index <n> ...`).

## Steps

1. `control_block_gaps.rs` and `control_block.rs` as pinned; the refusal's "Other routes" sentence adds `--field reachable` for reachable entries; update the doc comments that name the three gap kinds (`artifact-<i>`, `wiring-<i>`, `wiring_tests-<i>`) to include `reachable-<i>`. Edit the inline test `a_gap_past_the_end_of_its_list_is_not_disputable` to the new shape: a stage with two artifacts and two reachable entries; results `artifact-1`, `artifact-2`, `wiring-0`, `wiring_tests-0`, `reachable-1`, `reachable-2` all failed; expect `vec![(Artifacts, vec![1]), (Reachable, vec![1])]`.
2. `guidance.rs` `failure_guidance`: after the artifacts line add `{dispute} --field reachable --criterion-index <n> --reason "<why>"  ([reachable n])`; the doc names `[reachable n]` among the labels. In `guidance_tests.rs` extend `failure_guidance_names_every_route` with the reachable route.
3. `complete_verification_v2.rs` `reverify_reachable`: build the graph once. On `Err` from `build_for_worktree`, every completed definition's entries get `unevaluated_gaps(&definition.reachable, &error)` (a graph that cannot be built is a disputable failure for every entry, never a pass and never an `Err` that hides the labels). For each definition with gaps push `stage '<id>': <gap description>\n    → <suggestion>` lines exactly as today, then one line per failing definition: `A reachable entry no correct work could satisfy: loom stage dispute-criteria <iv-stage> --field reachable --owner-stage <id> --criterion-index <n> --reason "<why>"` (`<iv-stage>` is the integration-verify stage id the checks run for: find how `aggregated.rs` `stage_wiring_gaps` obtains it and use the same source; `<n>` stays a literal placeholder in the text). Keep reading `completed_definitions` (it reads the plan file, so an amended entry is what runs) and keep the single `bail!` with its existing heading `Aggregated reachable re-verification failed on the merged tree:`. The function must stay under 50 lines: split a helper if needed.

## Patterns

- `loom/src/verify/completion/aggregated.rs` `stage_wiring_gaps` for the owner dispute line. Do not copy its per-stage `emit` to stderr for reachable.

## Traps

- The outcome prefix is the label (`reachable`), the dispute value is the `as_str` (`reachable`); for `WiringTests` they differ (`wiring_tests` / `wiring-tests`): build each from the right accessor.
- `[reachable n]` is the plan index; a gap labelled by `gaps-verify` carries it; do not renumber.
- `loom/src/commands/stage/complete_verification_v2_tests.rs` `aggregated_reachable_reverified_in_iv` is edited by another unit to expect `stage 'wire-orphan': [reachable 0] orphan is not reachable from main`; produce exactly the line shape above.
- Until the other units return, the whole-crate check can show errors in files you do not own and for `unevaluated_gaps`; they are not yours.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'stage_service/control_block|verify/completion/(guidance|complete_verification_v2)'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/stage_service/control_block.rs loom/src/stage_service/control_block_gaps.rs loom/src/verify/completion/guidance.rs loom/src/verify/completion/guidance_tests.rs loom/src/verify/completion/complete_verification_v2.rs
wc -l loom/src/stage_service/control_block.rs loom/src/verify/completion/complete_verification_v2.rs
```

The first command must print nothing when you finish (errors naming only `unevaluated_gaps` are expected until `gaps-verify` returns).

## Report

Write `report.md`: files changed; the output tail of each check command; line counts; surprises; anything unresolved.
