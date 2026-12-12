# Brief: gaps-verify (codex sol)

Stage `approve-and-reachable-dispute` of the loom plan `PLAN-loom-priority-fixes`. Repository: the current checkout; Rust crate at `loom/`. You give every failing `reachable` entry an address `[reachable n]` carrying its index in the plan's `reachable` list, make a graph that cannot be built one disputable gap per entry, and let the recorded-outcome parser read the new label. The stage design is `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md` (read "Design", bullet "Reachable route, verification side"). Start after the `foundation` unit has returned (it adds `CriterionField::Reachable` and `CriterionField::GOAL_GAP_FIELDS` in `loom/src/models/dispute_criterion.rs`). Finish inside the 1500 s deadline.

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Every non-test source file stays at or under 400 lines and every function at or under 50 lines; `cargo fmt` can add lines: leave a margin.
- Edit only the files listed under "Files you own". Never edit a file under "Read-only".
- Do not run git commands and do not touch `.loom/`. Do not mention any AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment write CLI placeholders (`<n>`) inside backticks.
- Run only the check commands below; do not run `cargo test` (a later step runs the tests you write). `loom map` answers from the base tree and misses earlier units' edits.

## Files you own

- `loom/src/verify/goal_backward/reachable.rs`
- `loom/src/verify/goal_backward/reachable_tests.rs`
- `loom/src/verify/goal_backward/mod.rs` (keep the contract scaffold line the contract writer added: a `#[cfg(test)] mod reachable_index_contract_tests;` line)
- `loom/src/verify/goal_backward/static_gaps.rs`
- `loom/src/verify/goal_backward/gap_labels.rs`
- `loom/src/host_verify/child_complete.rs` (doc comment only)
- `loom/src/host_verify/verdict_reuse.rs` (doc comment only)

## Read-only

- `loom/src/models/dispute_criterion.rs` (`CriterionField::Reachable`, `GOAL_GAP_FIELDS`, `gap_label`)
- `loom/src/host_verify/kept.rs` (`eligible`), `loom/src/host_verify/child_kept.rs`
- Frozen contracts, never edited: `loom/src/verify/goal_backward/reachable_index_contract_tests.rs` (id `reachable-gap-keeps-its-plan-index`), `loom/src/verify/goal_backward/gap_labels_contract_tests.rs` (older; must still pass)

## Interfaces pinned

- `reachable.rs`: `pub fn verify_reachable(checks: &[ReachableCheck], graph: &WorktreeGraph) -> Vec<VerificationGap>` keeps its signature; each gap is prefixed `[reachable <index>] ` with the entry's index in `checks`, through `super::indexed_gaps(CriterionField::Reachable, index, vec![gap])`: enumerate BEFORE the filter that drops passing entries, so the index is the plan position, never the rank among failures.
- New `pub(crate) fn unevaluated_gaps(checks: &[ReachableCheck], error: &anyhow::Error) -> Vec<VerificationGap>`: one `GapType::Unreachable` gap per entry, description `could not be evaluated: {error:#} ({description})` labelled the same way (`[reachable <n>] could not be evaluated: ...`), suggestion `The source graph could not be built: fix the cause above, or dispute the entry with --field reachable`. The `gaps-routes` unit calls it by bare name from `complete_verification_v2.rs`.
- `mod.rs`: `fn reachable_gaps(stage_def: &StageDefinition, working_dir: &Path, plan_version: u32) -> Vec<VerificationGap>` (no `Result`): a `build_for_worktree` error goes to `unevaluated_gaps`. Both callers (`mod.rs` in the function that extends `gaps` near line 91, and `static_gaps.rs`) drop their `?`; remove an import that becomes unused.

## Steps

1. `reachable.rs`: label gaps as pinned; add `unevaluated_gaps`; the module doc names the label. `mod.rs` and `static_gaps.rs` as pinned.
2. Tests in `reachable_tests.rs`: edit the pinned test `missing_node_names_the_symbol` to `starts_with("[reachable 0] symbol not found: entrypoint")`; add a test that entries `[pass, fail, pass]` yield one gap labelled `[reachable 1]`; add one for `unevaluated_gaps` (two entries, two gaps labelled `[reachable 0]` and `[reachable 1]`, description containing `could not be evaluated`).
3. `gap_labels.rs`: `leading_label` accepts a label equal to `gap_label()` of any member of `CriterionField::GOAL_GAP_FIELDS` (so `reachable`; today it matches the literals `artifact | wiring | wiring_tests`); the module and function docs list `[reachable <n>]` and `reachable-<n>`. Add a test with a `[reachable 2]` gap: `goal_gap_ids` returns `["reachable-2"]`.
4. `child_complete.rs` `record_goal_gaps` doc: name `[reachable n]` among the labels and drop "reachability" from the list of failures that record nothing. `verdict_reuse.rs` `run_counts` doc: the kept outcomes of a failed run are held passes; the verdict completion it queues reruns them, because `kept::eligible` admits only `Complete` and `Check` and `child_complete::forget_unless_eligible` drops the stored passes. No code change in either file.

## Traps

- `[reachable n]` must be the plan index, never the rank among failing entries (the frozen contract builds three entries and expects `[reachable 1]` for the only failing one).
- A graph build failure is no longer an `Err` of `run_goal_backward_verification`; check both callers compile without `?` and that no doc says it errors.
- `loom/src/verify/goal_backward/gap_labels_contract_tests.rs` is older and frozen: the three existing labels keep their ids.
- Until the other units return, the whole-crate check can show errors in files you do not own; they are not yours.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'verify/goal_backward/(reachable|mod|static_gaps|gap_labels)|host_verify/(child_complete|verdict_reuse)'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/verify/goal_backward/reachable.rs loom/src/verify/goal_backward/reachable_tests.rs loom/src/verify/goal_backward/mod.rs loom/src/verify/goal_backward/static_gaps.rs loom/src/verify/goal_backward/gap_labels.rs loom/src/host_verify/child_complete.rs loom/src/host_verify/verdict_reuse.rs
wc -l loom/src/verify/goal_backward/mod.rs loom/src/verify/goal_backward/reachable.rs
```

The first command must print nothing when you finish.

## Report

Write `report.md`: files changed; the output tail of each check command; line counts; surprises; anything unresolved.
