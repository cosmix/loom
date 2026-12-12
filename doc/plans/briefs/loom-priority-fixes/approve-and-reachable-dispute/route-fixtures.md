# Brief: route-fixtures (loom-software-engineer)

Stage `approve-and-reachable-dispute` of `doc/plans/PLAN-loom-priority-fixes.md`. Codex units have written the reachable dispute route (indexed gaps, block guard, guidance, integration-verify re-run, adjudicator rule and prompt, signal label). They ran no fixture-backed tests. You write the fixture-backed tests of that work and converge the whole group to green. Start after `gaps-verify`, `gaps-routes`, `reachable-adjudication` and `text-and-doctrine` have returned. Read the stage's INVARIANTS line in `stage.md` (same directory) first; it is what reviewers check.

## Files you own (write)

- `loom/src/stage_service/control_block_gap_route_tests.rs` (declared from `control_block_gaps.rs` as `route_tests`)
- `loom/src/commands/stage/complete_verification_v2_tests.rs`
- `loom/src/host_verify/tests_kept.rs`

You are also the fix worker for the code the Codex units wrote, once the unit that wrote it has returned: `loom/src/verify/goal_backward/{reachable.rs,reachable_tests.rs,mod.rs,static_gaps.rs,gap_labels.rs}`, `loom/src/host_verify/{child_complete.rs,verdict_reuse.rs}`, `loom/src/stage_service/{control_block.rs,control_block_gaps.rs}`, `loom/src/verify/completion/{guidance.rs,guidance_tests.rs,complete_verification_v2.rs}`, `loom/src/orchestrator/adjudication/{plan_patch.rs,plan_patch_tests.rs,verdict.rs,apply.rs,prompt.rs}`, `loom/src/orchestrator/adjudication/prompt/{criterion_reachable.rs,criterion_entry.rs,tests_kinds.rs}`, `loom/src/orchestrator/signals/format/sections/goal_backward_section.rs`, `loom/src/models/dispute_criterion.rs`, `loom/src/cli/types_stage_disputes.rs`. Edit them only to fix a failing test or compile error, with the smallest change, and report each edit. Keep `control_block.rs` (399 lines) and `verdict.rs` (396 before) at or under 400.

## Read-only

- Frozen contracts, never edit (they define done): `loom/src/verify/goal_backward/reachable_index_contract_tests.rs` (`reachable-gap-keeps-its-plan-index`), `loom/src/stage_service/reachable_route_contract_tests.rs` (`failed-reachable-entry-refuses-a-block`), `loom/src/orchestrator/adjudication/reachable_verdict_contract_tests.rs` (`reachable-delete-needs-a-test-citation`), `loom/src/verify/goal_backward/gap_labels_contract_tests.rs` (older, must still pass)
- `loom/src/host_verify/kept.rs` (`eligible`), `child_kept.rs`; `loom/src/verify/completion/aggregated.rs`

## Steps

1. `complete_verification_v2_tests.rs`: edit the pinned assertion in `aggregated_reachable_reverified_in_iv` to `stage 'wire-orphan': [reachable 0] orphan is not reachable from main` and assert the output carries a dispute line naming `--field reachable --owner-stage wire-orphan`; add a test that rewrites the owner's `reachable` entry in the fixture's plan file (to a symbol the tree reaches) and then the same integration-verify completion passes (the re-run reads the plan through `completed_definitions`, so the amended entry is what runs). Add a test that a graph which cannot be built yields `[reachable n] could not be evaluated` for every entry rather than a bare error.
2. `control_block_gap_route_tests.rs`: add reachable entries to the fixture and a `reachable-0` route assertion (the refusal names `--field reachable --criterion-index 0`); a `reachable-<n>` past the list end is not a route.
3. `tests_kept.rs`: add `a_criterion_held_in_a_failed_run_runs_in_the_verdict_completion`: `Kept::new(&["true", "test -f never"])`; first `job()` fails; second `job()` fails with criterion 0 held (origin `Kept`, `runs(1)[0] == 1`); then `job_with(|r| r.kind = JobKind::VerdictComplete)`: criterion 0's outcome origin is `Ran` and `runs(1)[0] == 2`. Copy the `Kept` fixture from `a_verdict_completion_leaves_nothing_kept` in the same file; tests there are `#[serial]`. No production code changes in `verdict_reuse.rs` (doc only).
4. Converge. Run the scoped commands below until they pass, including the four frozen contracts and the pure tests the Codex units wrote (`reachable_tests.rs` `missing_node_names_the_symbol` now expects `[reachable 0] symbol not found: entrypoint`; `guidance_tests.rs` `failure_guidance_names_every_route`; `plan_patch_tests.rs`; `prompt/tests_kinds.rs`; `control_block_gaps.rs` inline test; `goal_backward_section` inline test; `cli::types_stage::disputes` and `models::dispute` tests). Do not weaken a frozen contract or an assertion to make it pass: a failing contract is a defect in the Codex-written code, fixed there.

## Traps

- `[reachable n]` is the plan index, never the rank among failing entries.
- A graph build failure is no longer an `Err` of `run_goal_backward_verification`.
- The frozen block-guard contract expects `dispute-criteria stage-blk --field reachable --criterion-index 1 --reason`.
- 50 lines per function applies to test functions too: split with helpers.
- Record mistakes and surprises with `loom memory note`.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- verify::goal_backward:: verify::completion:: stage_service::control_block commands::stage::complete::complete_verification_v2_tests host_verify::tests_kept host_verify::verdict_reuse orchestrator::adjudication:: orchestrator::signals::format::sections::goal_backward_section cli::types_stage:: models::dispute::
cargo fmt --manifest-path loom/Cargo.toml -- <each file you changed>
```

## Report

Files changed (and which Codex-written files you had to fix, with the defect); check results naming each frozen contract and whether it passes; surprises; anything unresolved.
