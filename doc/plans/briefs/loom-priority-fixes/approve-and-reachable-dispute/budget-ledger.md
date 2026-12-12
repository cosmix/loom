# Brief: budget-ledger (codex astra, algorithmically hard, effort xhigh)

Stage `approve-and-reachable-dispute` of `doc/plans/PLAN-loom-priority-fixes.md`. You make every dispute budget read "filed minus an approval baseline", and you make the filing code print and bound the new numbers. The stage design is `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md` (read "Design", bullet "Budget ledger"). Budget about 25 minutes; finish inside the 1500 s deadline. If you run out of time, write `report.md` with first line `TIMED OUT: partial work`, what is finished, and what remains in order.

## INVARIANTS (the stage's line; reviewers and a prober check it against your code)

Approve changes no filed counter and no audit row, only baselines, so every budget reads filed minus baseline and binds again for MAX more filings or cap more verdicts; a refused approve transition writes no baseline, resets no on-disk budget and cancels no host job; approve runs only while no native worker is admitted or unproven and no live worker or merge-resolver session exists, under the stage admission lock; a frozen stage's contract respawn count is never reset; the amendment cap is charged to the filing stage (dispute-id prefix before `:`, else the amended stage) and compared with that stage's baseline; a `[reachable n]` index is the entry's position in the plan's `reachable` list, never its rank among failing entries, and the same index is what filing validates and what the verdict patches; a reachable delete is accepted only with a cited test-path file; a `VerdictComplete` run keeps no pass, so a criterion held in the failed run it follows runs again.

Your part: no filed counter is ever written by approve or by anything you add; `spent` is the only number a budget test reads.

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Non-test files stay at or under 400 lines (`loom/src/stage_service/dispute.rs` is 384 lines today and must not grow; replacing its four-arm list-length match shrinks it) and functions at or under 50 lines; leave a 10% margin for `cargo fmt`.
- Edit only the files under "Files you own". Never edit a file under "Read-only".
- Run no git command and touch nothing under `.loom/`. Mention no AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment, write CLI placeholders such as `<n>` inside backticks. Do not add an intra-doc link to an item that is not in scope.
- Never add backward-compatibility or migration code; the stage-file field is simply `#[serde(default)]`.
- Run only the check commands below; do not run `cargo test`.
- `loom map` answers from the base tree and misses edits made during this run.

## Files you own

- `loom/src/models/stage/dispute_budgets.rs`
- `loom/src/stage_service/dispute.rs`
- `loom/src/stage_service/dispute_kinds.rs`

## Read-only

- `loom/src/models/dispute_criterion.rs` (the `foundation` unit has added `CriterionField::Reachable`, `GOAL_GAP_FIELDS`, `entries_in(self, &Stage) -> usize`)
- `loom/src/orchestrator/adjudication/apply_persist.rs` (`persist_verdict_result`: the stale-verdict guard compares `dispute_count`; it is why no filed counter may be zeroed)
- Frozen contracts, never edited: `loom/src/commands/stage/human_review_approve_contract_tests.rs`, `loom/src/stage_service/reachable_route_contract_tests.rs`
- Tests other units fix: `loom/src/stage_service/dispute_filing_tests.rs`, `loom/src/daemon/server/dispute_kinds_tests.rs`, `loom/src/daemon/server/dispute_owner_tests.rs` (they pin the message substrings listed under Traps)

## Interfaces pinned

In `loom/src/models/stage/dispute_budgets.rs` (the `approve-flow` and `cap-charge` units and the later `retry-bounds` stage consume these exactly; do not rename or reshape):

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalBaseline {
    #[serde(default)] pub criterion: u32,
    #[serde(default)] pub findings: u32,
    #[serde(default)] pub contract: u32,
    #[serde(default)] pub integrity: u32,
    #[serde(default)] pub impact: u32,
    #[serde(default)] pub freeze_refusal: u32,
    #[serde(default)] pub amendments: u32,
}
// DisputeTally gains: #[serde(default)] pub approved: ApprovalBaseline,
pub fn spent(stage: &Stage, kind: &DisputeKind) -> u32;            // filed minus baseline, saturating
pub fn record_approval(stage: &mut Stage, amendments_charged: u32); // baseline := filed for every kind; amendments := amendments_charged
```

`exhausted` and `Stage::dispute_budget_exhausted` (find it with `loom map --find-all dispute_budget_exhausted`) read `spent`. `filed`, `filed_total` and `spend` are unchanged. `DisputeTally` is flattened into `Stage`, so `approved` is a top-level key of the stage file.

## Steps

0. FIRST, before anything else: in `stage_service/dispute.rs` replace the four-arm list-length match in `refusal` (`CriterionField::WiringTests => stage.wiring_tests.len()` and its siblings) with `field.entries_in(stage)`, and make the `owner_wiring_len` to `owner_list_len` change of step 2. The `foundation` unit added `CriterionField::Reachable`, which makes that match non-exhaustive, so the whole lib stays red (and `reachable-adjudication` cannot run its tests) until this edit is written. Write it before the budget work below.
1. `dispute_budgets.rs`: add the struct, the `approved` field, `spent`, `record_approval`; switch `exhausted` and `dispute_budget_exhausted` to `spent`. Update the module doc: counters are monotone, approve moves baselines. Edit the pinned test `every_criterion_field_spends_the_criterion_budget`: add `CriterionField::Reachable`, expect `dispute_count == 5`. Add tests: `record_approval` then `exhausted` is false for every `DisputeKind` variant while `filed` is unchanged; `MAX_DISPUTES_PER_KIND` further `spend` calls exhaust the kind again; `spent` saturates at 0 when a baseline exceeds the count. Keep `tally_keys_stay_top_level_in_the_stage_file` passing.
2. `stage_service/dispute.rs`: `exhausted_refusal` prints `spent` for the criterion kind (identical text before any approval); `refusal` takes the list length from `field.entries_in(stage)` (removes the four-arm match); rename `owner_wiring_len` to `owner_list_len`, admitting `Wiring` and `Reachable` and returning `owner_stage.wiring.len()` or `owner_stage.reachable.len()`, and update its caller. The refusal for a non-integration-verify stage that names an owner reads "...only one re-verifies another stage's wiring and reachable entries...". Update the module doc's list of fields.
3. `stage_service/dispute_kinds.rs`: `escalate_exhausted` prints `spent` in both texts.

## Patterns

- Copy the shape of `filed` and `spend` (one `match` over `DisputeKind`) for `spent` and `record_approval`; do not duplicate the match arms in a second place that can drift: `spent` may call `filed` and subtract the matching baseline field.

## Traps

- Never zero a filed counter: `persist_verdict_result` would accept a stale verdict whose loaded `dispute_count` repeats (ABA).
- Messages must keep the substrings `--field wiring`, `not completed`, `not merged`, `names the filing stage`, `invalid --owner-stage` and `out of range for --field` (pinned in `daemon/server/dispute_owner_tests.rs` and `stage_service/dispute_filing_tests.rs`).
- `stage.tally` equality: `assert_eq!(stage.tally, DisputeTally::default())` is used in tests; a default `ApprovalBaseline` keeps it true.
- Until the sibling units return, the whole-crate check can show errors in files you do not own (`plan/amendment`, `commands/stage/human_review*`, `orchestrator/adjudication`); they are not yours. The `dispute.rs` match is yours and is step 0 for that reason.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'models/stage/dispute_budgets.rs|stage_service/dispute.rs|stage_service/dispute_kinds.rs'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/models/stage/dispute_budgets.rs loom/src/stage_service/dispute.rs loom/src/stage_service/dispute_kinds.rs
wc -l loom/src/stage_service/dispute.rs loom/src/models/stage/dispute_budgets.rs loom/src/stage_service/dispute_kinds.rs
```

The first command must print nothing.

## Report

Write `report.md`: files changed; the output of each check command and the line counts; surprises; anything unresolved.
