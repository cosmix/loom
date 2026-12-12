# Brief: approve-fixtures (loom-software-engineer)

Stage `approve-and-reachable-dispute` of `doc/plans/PLAN-loom-priority-fixes.md`. Codex units have written the approve release, the baselines and the amendment-cap change (they ran no fixture-backed tests). You write the fixture-backed tests of that work and converge the whole group to green. Start after `budget-ledger`, `approve-flow` and `cap-charge` have returned. Read the stage's INVARIANTS line in `stage.md` (same directory) first; it is what reviewers check.

## Files you own (write)

- `loom/src/commands/stage/human_review_tests.rs`
- `loom/src/stage_service/dispute_filing_tests.rs`
- `loom/src/daemon/server/dispute_kinds_tests.rs` (a test module of `stage_service/dispute_kinds.rs`)
- `loom/src/daemon/server/dispute_owner_tests.rs` (a test module of `stage_service/dispute.rs`)

You are also the fix worker for the code the Codex units wrote: you may edit `loom/src/models/stage/dispute_budgets.rs`, `loom/src/stage_service/dispute.rs`, `loom/src/stage_service/dispute_kinds.rs`, `loom/src/commands/stage/human_review.rs`, `loom/src/commands/stage/human_review_budgets.rs`, `loom/src/plan/amendment.rs`, `loom/src/plan/amendment/apply.rs` and `loom/src/plan/amendment/charged_tests.rs` only to fix a failing test or a compile error, with the smallest change, and you report each edit. Keep each non-test file at or under 400 lines (`stage_service/dispute.rs` was 384).

## Read-only

- Frozen contracts, never edit (they define done): `loom/src/commands/stage/human_review_approve_contract_tests.rs` (ids `approve-releases-every-dispute-kind`, `approve-releases-the-amendment-cap`), `loom/src/stage_service/reachable_route_contract_tests.rs` (id `reachable-index-is-checked-against-the-reachable-list`)
- `loom/src/commands/stage/skip_retry.rs` and its tests (`skip_retry_tests.rs` `retry_leaves_a_frozen_stage_budget_alone`, `skip_retry_host_job_tests.rs`), `loom/src/commands/stage/native_gate_contract_tests.rs` (`seed`): the fixtures you copy
- `loom/tests/session_auth_and_stalls_contracts.rs` (`approve_resets_stall_recoveries`) and `loom/tests/adjudication_e2e.rs`: must pass unchanged (approve with no `plan_versions/` creates nothing)

## Interfaces (written by the Codex units; do not rename)

`dispute_budgets::{ApprovalBaseline, spent, record_approval}`; `human_review::handle_approve` (`pub(super)`), `human_review_budgets::{ApprovalCounts, counts_before_approval, release_budgets}`; `plan::amendment::verdicts_charged`; `stage_service/dispute.rs` `owner_list_len`.

## Steps

1. `human_review_tests.rs`, the pinned edits: `test_human_review_approve_resets_an_unfrozen_stage_contract_budget` now asserts `freeze_refusal_disputes` stays 3 and `spent` of a freeze refusal is 0 (keep its contract-budget assertion); rename `approval_allows_a_new_freeze_refusal_without_resetting_other_budgets` to `approval_releases_every_dispute_budget` and assert, after approve and a new freeze refusal, freeze counter 4 with spent 1 and `contract_disputes` 2 with spent 0.
2. `human_review_tests.rs`, new tests: approve then a criterion filing leaves `evidence_rounds == 0` and the filing is created; a refused transition (stage left `NeedsHumanReview` before the closure) leaves `tally.approved` at its default and cancels no job; `approve_refuses_while_a_native_worker_is_admitted` (seed an admitted worker for the stage as `native_gate_contract_tests.rs` `seed` does with `create_invocation`; approve returns an error naming the unit, the stage stays `NeedsHumanReview`, `tally.approved` is default); `approve_cancels_the_stages_host_job` (queue a `JobKind::Check` job as `skip_retry_host_job_tests.rs` does, approve, the current record is `Cancelled` with detail `stage approved`); `approve_leaves_a_frozen_stage_contract_budget_alone` (as `skip_retry_tests.rs` `retry_leaves_a_frozen_stage_budget_alone`: `write_test_freeze`, three `spend_attempt`, approve, `attempts_spent` still 3).
3. `dispute_filing_tests.rs`: a reachable filing at the last index is created, one past the end is refused with `out of range for --field reachable`.
4. `dispute_owner_tests.rs`: an integration-verify stage files `--field reachable` against a completed, merged owner with two reachable entries (index 1 accepted, index 2 refused); keep the pinned `the_owner_must_be_completed_and_the_field_wiring` unchanged. `dispute_kinds_tests.rs`: reuse its fixtures; a stage whose findings (and, where the module has fixtures, integrity and impact) budget is at `MAX_DISPUTES_PER_KIND`, after `record_approval`, files that kind again with `Response::DisputeCreated`.
5. Converge: run the scoped commands below until they pass, including `plan::amendment::charged_tests` (the Codex-written tests in `loom/src/plan/amendment/charged_tests.rs`: gate any test taking plan locks on `crate::process::sandbox_probe::skip_without_plan_locks`) and the frozen contracts. Do not weaken a frozen contract or an assertion to make it pass: a failing contract is a defect in the Codex-written code, fixed there.

## Traps

- Never zero a filed counter to make a test pass: `persist_verdict_result` would accept a stale verdict (ABA); every budget reads filed minus baseline.
- Take no `PlanVersionsLock` inside an `update_stage` closure.
- Tests are `#[serial]` where the existing ones in the same file are.
- 50 lines per function applies to test functions too: split with helpers.
- Record mistakes and surprises with `loom memory note`.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- commands::stage::human_review models::stage::dispute_budgets stage_service:: plan::amendment::
cargo test --manifest-path loom/Cargo.toml --test session_auth_and_stalls_contracts --test adjudication_e2e
cargo fmt --manifest-path loom/Cargo.toml -- <each file you changed>
```

## Report

Files changed (and which Codex-written files you had to fix, with the defect); check results naming each frozen contract and whether it passes; surprises; anything unresolved.
