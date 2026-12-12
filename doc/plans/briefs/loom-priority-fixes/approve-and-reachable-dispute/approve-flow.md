# Brief: approve-flow (codex astra, algorithmically hard, effort xhigh)

Stage `approve-and-reachable-dispute` of `doc/plans/PLAN-loom-priority-fixes.md`. You rebuild `loom stage human-review --approve` so it takes the stage admission lock, refuses while a native worker is admitted or unproven, releases every parking budget through one function, and cancels the stage's host job once the requeue stands. The stage design is `doc/plans/briefs/loom-priority-fixes/approve-and-reachable-dispute/stage.md` (read "Counter table" and "Design", bullet "Approve flow"). Budget about 25 minutes; finish inside the 1500 s deadline. If you run out of time, write `report.md` with first line `TIMED OUT: partial work`, what is finished, and what remains in order.

## INVARIANTS (the stage's line; reviewers and a prober check it against your code)

Approve changes no filed counter and no audit row, only baselines, so every budget reads filed minus baseline and binds again for MAX more filings or cap more verdicts; a refused approve transition writes no baseline, resets no on-disk budget and cancels no host job; approve runs only while no native worker is admitted or unproven and no live worker or merge-resolver session exists, under the stage admission lock; a frozen stage's contract respawn count is never reset; the amendment cap is charged to the filing stage (dispute-id prefix before `:`, else the amended stage) and compared with that stage's baseline; a `[reachable n]` index is the entry's position in the plan's `reachable` list, never its rank among failing entries, and the same index is what filing validates and what the verdict patches; a reachable delete is accepted only with a cited test-path file; a `VerdictComplete` run keeps no pass, so a criterion held in the failed run it follows runs again.

Your part: ordering and check-then-use. Every refusal happens before any write; every reset runs inside the one locked `update_stage` closure, after `try_approve_review` re-validates the on-disk status; the host job is cancelled only after the transition stands.

## Rules you must follow

- Write complete code: no TODO, no stub, no `unimplemented!`, no placeholder text.
- Non-test files stay at or under 400 lines and functions at or under 50 lines; leave a 10% margin for `cargo fmt`.
- Edit only the files under "Files you own". Never edit a file under "Read-only".
- Run no git command and touch nothing under `.loom/`. Mention no AI tool in code or comments.
- Use `rg`, never `grep`. In a `///` comment, write CLI placeholders such as `<n>` inside backticks. Never write backward-compatibility code.
- Import every cross-module function with `use` and call it by its bare name (`ensure_no_native_workers`, `lock`, `cancel`, `verdicts_charged`, `record_approval`, `reset_contract_budget`): the source graph behind the stage's `reachable` checks does not bind module-qualified calls. If a bare `lock` or `cancel` would be ambiguous with a name already imported in the file, import under an alias (`use ... as stage_admission_lock`) and call the alias.
- Run only the check commands below; do not run `cargo test`.
- `loom map` answers from the base tree and misses edits made during this run.

## Files you own

- `loom/src/commands/stage/human_review.rs`
- `loom/src/commands/stage/human_review_budgets.rs` (new)

## Read-only

- `loom/src/models/stage/dispute_budgets.rs` (the `budget-ledger` unit adds `ApprovalBaseline`, `spent`, `record_approval(stage, amendments_charged)`)
- `loom/src/plan/amendment.rs` (the `cap-charge` unit adds `pub fn verdicts_charged(work_dir: &Path, stage_id: &str) -> Result<u32>`)
- `loom/src/commands/stage/skip_retry.rs`: `retry_in` and `persist_retry_delta` are the order you copy (admission lock, native-worker gate, host-job cancel with a warning on failure); `reset_contract_budget` (line near 331) is what you call
- `loom/src/fs/stage_admission.rs` (`lock`), `loom/src/native_worker/gate.rs` (`ensure_no_native_workers`), `loom/src/host_verify/submit.rs` (`cancel`), `loom/src/verify/contracts/store.rs` (`reset_attempts`: leaves a frozen stage's count alone)
- Frozen contracts, never edited: `loom/src/commands/stage/human_review_approve_contract_tests.rs` (ids `approve-releases-every-dispute-kind`, `approve-releases-the-amendment-cap`; they call `handle_approve(stage_id, work_dir)`)
- `loom/src/commands/stage/human_review_tests.rs` (another unit edits it)

## Interfaces pinned for `retry-bounds` (a later stage consumes these unchanged; do not rename, reshape or add fields)

`loom/src/commands/stage/human_review_budgets.rs`, declared in `human_review.rs` as `#[path = "human_review_budgets.rs"] mod budgets;`:

```rust
pub(super) struct ApprovalCounts { pub(super) amendments: u32 }
pub(super) fn counts_before_approval(stage_id: &str, work_dir: &Path) -> Result<ApprovalCounts>;
pub(super) fn release_budgets(stage: &mut Stage, work_dir: &Path, counts: &ApprovalCounts) -> Result<()>;
```

`loom/src/models/stage/dispute_budgets.rs` (written by `budget-ledger`): `pub struct ApprovalBaseline { criterion, findings, contract, integrity, impact, freeze_refusal, amendments: u32 }`, `pub fn spent(stage: &Stage, kind: &DisputeKind) -> u32`, `pub fn record_approval(stage: &mut Stage, amendments_charged: u32)`.

`retry-bounds` will add `stage.release_retry_bounds(now)` inside `release_budgets` after `record_approval`, and its rows to the counter table in the doc comment of `release_budgets`. Leave the doc comment's table easy to extend (one row per counter).

`human_review.rs`: `handle_approve` becomes `pub(super) fn handle_approve(stage_id: &str, work_dir: &Path) -> Result<()>` (the frozen contract calls it).

## Steps

1. `human_review_budgets.rs`: `counts_before_approval` calls `verdicts_charged(work_dir, stage_id)` and returns `ApprovalCounts { amendments }`; it runs outside the stage lock. `release_budgets` zeroes `stage.fix_attempts`, `stage.stall_recoveries`, `stage.merge.handbacks`, calls `reset_contract_budget(stage, work_dir)?` (it checks for contracts itself and ends in `store::reset_attempts`, which writes nothing for a frozen stage), then `record_approval(stage, counts.amendments)`. Its doc comment carries the counter table's "none needed" rows, each with the line that makes it so: `evidence_rounds` (zeroed by every filing in `stage_service/dispute.rs` and `dispute_kinds.rs`; the cap is read only on a `NeedsAdjudication` stage); adjudication and apply attempts (per dispute id; approve closes open disputes); evidence nonces (per `(stage_id, session_id)` checkpoint; approve queues a fresh session); merge-resolver attempts (cleared by the routing that parks the stage, `merge_handler/review_route.rs` and `resolver_give_up.rs`); `retry_count` (parks at `Blocked`; its lever is `loom stage retry`). Add no freeze check of your own.
2. `human_review.rs` `handle_approve`, in this order: `let _admission = lock(work_dir, stage_id)?;` held to the end of the function; `refuse_live_writer` (its first statement becomes `ensure_no_native_workers(work_dir, stage_id)?;`, then the existing live-worker and merge-resolver refusals with their text unchanged); the dispute-dir lock `lock_stage_dispute_dir(...)`; `counts_before_approval`; close open disputes exactly as today (only while the stage is `NeedsHumanReview`); `update_stage(stage_id, work_dir, |stage| { stage.try_approve_review()?; release_budgets(stage, work_dir, &counts) })?`; then `if let Err(error) = cancel(work_dir, stage_id, "stage approved") { eprintln!("Warning: could not cancel the host job of stage '{stage_id}': {error:#}"); }` (the handling `persist_retry_delta` has: a failed cancel never fails the approve); then print. Remove the old inline resets and the `contracts.is_empty()` freeze-refusal branch (`release_budgets` replaces them; the freeze-refusal counter is no longer zeroed, its baseline moves instead).
3. Change the two printed lines that say approve gives "fresh fix attempts" (the "Available actions" line and the `approved:` line) to say every parking budget is released, for example `Queue a fresh session with every parking budget released`. No test pins either string.
4. Update the `handle_approve` doc comment: lock order admission, dispute dir, plan versions (released before the stage lock), stage store; this is the order verdict apply uses, so there is no inversion; an operator `loom stage amend` landing between the count and the transition leaves the baseline one low, which only makes the cap stricter; keep the existing paragraph on why the resets run inside the same locked closure after `try_approve_review`.

## Patterns

- `loom/src/commands/stage/skip_retry.rs` `retry_in` / `persist_retry_delta` for lock order, gate and cancel handling. Do not copy anything that zeroes a filed dispute counter.

## Traps

- Take the admission lock before the dispute-directory lock, never after (`loop_recovery` `reset_and_cancel` takes them in that order; the daemon's callers use the timed lock variants).
- Do not take `PlanVersionsLock` inside the `update_stage` closure: verdict apply takes plan versions before the stage lock. `counts_before_approval` reads before it.
- A refused transition (the on-disk stage no longer `NeedsHumanReview`) must write no baseline: `release_budgets` runs only after `try_approve_review` succeeded inside the closure.
- `merge.handbacks` is zeroed by approve and by `apply_reset` only; keep the zeroing. The merge-resolver attempts file is a different counter, cleared elsewhere.
- Until sibling units return, the whole-crate check can show errors in files you do not own and for symbols the siblings add (`verdicts_charged`, `record_approval`); they are not yours.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --tests --message-format short 2>&1 | rg 'commands/stage/human_review.rs|commands/stage/human_review_budgets.rs'
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/commands/stage/human_review.rs loom/src/commands/stage/human_review_budgets.rs
wc -l loom/src/commands/stage/human_review.rs loom/src/commands/stage/human_review_budgets.rs
```

The first command prints nothing once the siblings' symbols exist; errors that name only `verdicts_charged`, `record_approval` or `ApprovalBaseline` before then are expected.

## Report

Write `report.md`: files changed; the output of each check command and the line counts; surprises; anything unresolved.
