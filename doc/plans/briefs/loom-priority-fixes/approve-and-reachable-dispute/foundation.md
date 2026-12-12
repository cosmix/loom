# Brief: foundation (codex terra, effort medium)

Stage `approve-and-reachable-dispute` of `doc/plans/PLAN-loom-priority-fixes.md`. You add the `reachable` value every other unit of this stage builds on. You run first and alone: the other units start when you return. The stage's full design is in `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md`; read its "Design" section, "Seam" bullet only.

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Non-test files stay at or under 400 lines and functions at or under 50 lines; `cargo fmt` can add lines, so leave a 10% margin.
- Edit only the files under "Files you own". Never edit a file under "Read-only".
- Run no git command and touch nothing under `.loom/`. Mention no AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment, write a CLI placeholder such as `<n>` inside backticks; the stage's gate builds rustdoc with warnings denied.
- Run only the check commands below. Do not run `cargo test`: the unit tests you write are run by a later step.
- `loom map --find-all/--outline/--impact` answer from the base tree and miss edits made during this run.

## Files you own

- `loom/src/models/dispute_criterion.rs`
- `loom/src/cli/types_stage_disputes.rs`

## Read-only

- `loom/src/plan/amendment.rs` (`AmendmentField::Reachable` already exists)
- `loom/src/models/stage/types.rs` (`Stage.acceptance`, `wiring`, `wiring_tests`, `artifacts`, `reachable`)
- Frozen contract files, never edited: `loom/src/commands/stage/human_review_approve_contract_tests.rs`, `loom/src/stage_service/reachable_route_contract_tests.rs`, `loom/src/verify/goal_backward/reachable_index_contract_tests.rs`, `loom/src/orchestrator/adjudication/reachable_verdict_contract_tests.rs`

## Interfaces pinned

In `loom/src/models/dispute_criterion.rs`:

- `CriterionField::Reachable`, declared after `Artifacts`, doc ``/// `reachable`: the stage's reachable entries (plan version 2).``
- `as_str(Reachable) == "reachable"`, `gap_label(Reachable) == "reachable"`, `amendment_field(Reachable) == AmendmentField::Reachable`.
- In `impl CriterionField`: `pub const GOAL_GAP_FIELDS: [CriterionField; 4] = [CriterionField::Artifacts, CriterionField::Wiring, CriterionField::WiringTests, CriterionField::Reachable];` with a doc line: the lists whose goal-backward gaps carry an `[<label> n]` address, in the order a block refusal names them.
- `pub fn entries_in(self, stage: &Stage) -> usize` returning the length of `stage.acceptance`, `stage.wiring`, `stage.wiring_tests`, `stage.artifacts` or `stage.reachable`. Import `crate::models::stage::Stage`.

In `loom/src/cli/types_stage_disputes.rs`:

- `DisputeField::Reachable` between `Artifacts` and `ImpactTests`, doc `/// The stage's reachable entries.`; `to_field` maps it to `Some(CriterionField::Reachable)`.
- `--field` help: list `reachable` after `artifacts`, and `[reachable n]` after `[artifact n]`.
- `--owner-stage` help: with `--field wiring` or `reachable`, from an integration-verify stage: the completed stage whose list `--criterion-index` names, as the aggregated re-verification labels a failure `<stage>: [wiring n]` or `<stage>: [reachable n]`.
- In `TryFrom<DisputeCriteriaArgs>`, the owner check admits `Wiring` and `Reachable`; its message becomes `--owner-stage names another stage's wiring or reachable list; use it with --field wiring or --field reachable`. Keep the substring `use it with --field wiring`: the existing test `owner_stage_names_another_stages_wiring_only` pins it.
- Doc of `CriteriaDispute::Entry`: mention reachable among the lists.

## Steps

1. Edit `dispute_criterion.rs` as pinned. Done when the check command below prints no line naming your two files.
2. Edit `types_stage_disputes.rs` as pinned.
3. Tests. In the existing `mod tests` of `types_stage_disputes.rs`: `--field reachable --criterion-index 1` parses to `CriteriaDispute::Entry` with `CriterionField::Reachable` and indices `[1]`; `--field reachable --owner-stage up --criterion-index 0` parses with owner `up`. Copy the shape of `owner_stage_names_another_stages_wiring_only` and its `parsed` helper. In `dispute_criterion.rs` add a `#[cfg(test)] mod tests` with one test: serde of `CriterionField::Reachable` is `"reachable"`, and `entries_in` of a `Stage` with two reachable entries is 2 (`Stage::default()` with its `reachable` field set to two `ReachableCheck` entries, as `loom/src/models/stage/dispute_budgets.rs` tests build stages; `ReachableCheck` is in `loom/src/plan/schema/types.rs`).

## Patterns

- `loom/src/models/dispute_criterion.rs` `Artifacts` arms: copy their shape.
- Do not change the serde attribute (`kebab-case` already yields `reachable`).

## Traps

- `loom/src/models/dispute_artifacts_contract_tests.rs` and `loom/src/cli/artifacts_field_contract_tests.rs` are frozen and must still pass.
- Adding the variant makes four exhaustive matches fail to compile in files you do not own (`orchestrator/adjudication/plan_patch.rs`, `prompt.rs`, `apply.rs`, and the list-length match in `stage_service/dispute.rs`); that is expected and is not yours. `dispute_transport.rs` has a catch-all arm and needs no edit.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'models/dispute_criterion.rs|cli/types_stage_disputes.rs'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/models/dispute_criterion.rs loom/src/cli/types_stage_disputes.rs
```

The first command must print nothing. Errors in other files are not yours; name them in the report.

## Report

Write `report.md`: files changed; the output of each check command; surprises; anything unresolved.
