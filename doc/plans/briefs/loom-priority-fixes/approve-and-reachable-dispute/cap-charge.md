# Brief: cap-charge (codex astra, algorithmically hard, effort xhigh)

Stage `approve-and-reachable-dispute` of `doc/plans/PLAN-loom-priority-fixes.md`. You change the per-stage amendment cap so it is charged to the stage that files the dispute, compared with that stage's approval baseline, and readable by approve. The stage design is `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md` (read "Design", bullet "Amendment cap"). Budget about 20 minutes; finish inside the 1500 s deadline. If you run out of time, write `report.md` with first line `TIMED OUT: partial work`, what is finished, and what remains in order.

## INVARIANTS (the stage's line; reviewers and a prober check it against your code)

Approve changes no filed counter and no audit row, only baselines, so every budget reads filed minus baseline and binds again for MAX more filings or cap more verdicts; a refused approve transition writes no baseline, resets no on-disk budget and cancels no host job; approve runs only while no native worker is admitted or unproven and no live worker or merge-resolver session exists, under the stage admission lock; a frozen stage's contract respawn count is never reset; the amendment cap is charged to the filing stage (dispute-id prefix before `:`, else the amended stage) and compared with that stage's baseline; a `[reachable n]` index is the entry's position in the plan's `reachable` list, never its rank among failing entries, and the same index is what filing validates and what the verdict patches; a reachable delete is accepted only with a cited test-path file; a `VerdictComplete` run keeps no pass, so a criterion held in the failed run it follows runs again.

Your part: the cap counts distinct base verdict ids in the audit log and never writes an audit row or a counter; the stage whose count it reads is the stage that parks (`escalate_amendment_cap`, which parks the FILING stage).

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Non-test files stay at or under 400 lines and functions at or under 50 lines; leave a 10% margin for `cargo fmt`. `loom/src/plan/amendment.rs` is 326 lines.
- Edit only the files under "Files you own". Never edit a file under "Read-only".
- Run no git command and touch nothing under `.loom/` of the repository (the test fixtures build their own temporary `.loom/work` directory). Mention no AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment, write CLI placeholders such as `<n>` inside backticks. Never write backward-compatibility code.
- Do not add a new import of a name that is already in scope through `use super::*;` in `apply.rs`.
- Run only the check commands below; do not run `cargo test` (the tests you write need plan locks, which your sandbox may lack; a later step runs them).
- `loom map` answers from the base tree and misses edits made during this run.

## Files you own

- `loom/src/plan/amendment.rs`
- `loom/src/plan/amendment/apply.rs`
- `loom/src/plan/amendment/charged_tests.rs` (new; declare it in `amendment.rs` as `#[cfg(test)] mod charged_tests;` in the alphabetical block of test modules, before `fence_tests`)

## Read-only

- `loom/src/models/stage/dispute_budgets.rs` (the `budget-ledger` unit adds `stage.tally.approved: ApprovalBaseline` with a `pub amendments: u32` field; it lands beside you, so a compile error naming `approved` is expected until it does)
- `loom/src/plan/amendment/journal.rs` (`PlanVersionsLock`, `read_audit_rows`, `plan_versions_dir`, `AuditRow`)
- `loom/src/orchestrator/adjudication/apply_accept.rs` (`audit_key`: another stage's verdict is keyed `<filing stage>:<id>`; stage ids hold neither `:` nor `.`), `apply.rs` (`escalate_amendment_cap`)
- `loom/src/plan/amendment/cap_error_tests.rs` pins the `AmendmentCapExceeded` message format: keep it. `loom/tests/adjudication_e2e.rs` asserts `amendments_applied`: leave `count_amendments_for_stage` and that field alone.
- Frozen contract, never edited: `loom/src/commands/stage/human_review_approve_contract_tests.rs` (id `approve-releases-the-amendment-cap`, drives `apply_amendment` then approve then `apply_amendment` with `max_amendments_per_stage: 1`)

## Interfaces pinned

`loom/src/plan/amendment/apply.rs`:

```rust
fn charged_stage<'a>(dispute_id: Option<&'a str>, amended: &'a str) -> &'a str; // prefix before ':' of the dispute id, else the amended stage
pub(super) fn count_charged(rows: &[AuditRow], stage_id: &str) -> u32;          // distinct base verdict ids charged to stage_id; a row without a dispute id counts once
```

`loom/src/plan/amendment.rs`, beside `count_amendments_for_stage` (defined there, NOT re-exported: the stage's `reachable` check binds an import `use crate::plan::amendment::verdicts_charged` to this definition):

```rust
pub fn verdicts_charged(work_dir: &Path, stage_id: &str) -> Result<u32>;
```

`verdicts_charged`: when `plan_versions_dir(work_dir)` does not exist, return `Ok(0)` and create nothing (approve must work where no amendment ever ran; `loom/tests/session_auth_and_stalls_contracts.rs` `approve_resets_stall_recoveries` drives approve with no such directory); otherwise take `PlanVersionsLock::acquire(work_dir)?`, `read_audit_rows(work_dir)?`, and return `count_charged(&rows, stage_id)`. Import it with `use apply::count_charged;` and call it by that bare name (the stage's `reachable` check follows bare-name calls only).

## Steps

1. `apply.rs`: add `charged_stage` and `count_charged`. A row's charged stage is `charged_stage(row.dispute_id.as_deref(), &row.stage_id)`. `count_charged` counts, for rows whose charged stage equals `stage_id`, one per distinct `base_dispute_id` (the part before `.`; so `iv:1.0` and `iv:1.1` are one verdict), and one per row without a dispute id. `count_verdicts(rows, request)` becomes `count_charged(rows, charged_stage(request.dispute_id.as_deref(), &request.stage_id))`; `continues_counted_verdict` considers only rows charged to the request's charged stage.
2. `prepare_content`: compute the request's charged stage; load that stage with `load_stage` before the cap check (an unreadable charged stage is an error: fails closed); compare `count.saturating_sub(stage.tally.approved.amendments) >= cap && !continues_counted_verdict(..)`; `AmendmentCapExceeded.applied` carries the same difference and its `stage_id` stays the charged stage. Keep `load_stage(&request.stage_id, work_dir)?` for the amended stage (load it once when both ids are equal).
3. `amendment.rs`: add `verdicts_charged` and the `charged_tests` module declaration.
4. `charged_tests.rs` (use `super::retry_tests::{fixture, request}`; gate each test that takes the plan locks on `crate::process::sandbox_probe::skip_without_plan_locks` as `loom/tests/plan_amendment_integration.rs` does; write the plan with an `adjudication: max_amendments_per_stage: 1` line as `orchestrator/adjudication/apply_accept_tests.rs` `a_verdict_past_the_cap_applies_nothing_and_escalates` writes it). Tests: an integration-verify verdict keyed `iv:1.0` that amends stage `a` is charged to `iv`, not `a` (`count_charged(rows, "a") == 0`, `count_charged(rows, "iv") == 1`); an operator row (no dispute id) counts for the amended stage; a two-patch verdict (`1.0`, `1.1`) counts once; `verdicts_charged` on a work dir without `plan_versions/` is 0 and leaves the directory absent; with cap 1, a baseline of 1 on the charged stage (`stage.tally.approved.amendments = 1`, saved with `save_stage`) admits one more verdict and refuses the next with `is_amendment_cap_error`.

## Patterns

- `count_amendments_for_stage` in `amendment.rs` for the shape of `verdicts_charged`. Do not copy its per-row count: the cap counts distinct base verdict ids.
- `loom/src/plan/amendment/retry_tests.rs` `fixture` and `request` for amendment test setup.

## Traps

- Do not take `PlanVersionsLock` inside `apply_amendment`'s own path again: it already holds the lock; `verdicts_charged` is for callers outside it (approve).
- A stage's own bare dispute id `1` and another stage's `iv:1` are different verdicts; never compare dispute ids across charged stages.
- 400-line limit on `amendment.rs`; 50 lines per function.
- Until `budget-ledger` returns, `tally.approved` does not exist: the compile error naming it is expected.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'plan/amendment.rs|plan/amendment/apply.rs|plan/amendment/charged_tests.rs'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/plan/amendment.rs loom/src/plan/amendment/apply.rs loom/src/plan/amendment/charged_tests.rs
wc -l loom/src/plan/amendment.rs loom/src/plan/amendment/apply.rs
```

The first command prints nothing once `budget-ledger` has returned; before then it may print only errors naming `approved`.

## Report

Write `report.md`: files changed; the output of each check command and the line counts; surprises; anything unresolved.
